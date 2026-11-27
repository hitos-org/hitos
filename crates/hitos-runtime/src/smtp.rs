// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! `smtp` connector: sends `email.send` with the user's mail server. Configuration in
//! `connectors.json` (outside the plan): `{"type": "smtp", "host", "port", "tls": "implicit" | "starttls" |
//! "none", "user", "passwordEnv", "from"}`. The password is never written: it is read from the environment variable
//! named by `passwordEnv`. Port 465 → direct TLS; 587 → STARTTLS; `none` only for a local relay.

use crate::{raw, Connector, Ctx};
use hitos_core::{msg, Msg};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

pub(crate) struct Smtp {
    pub host: String,
    pub port: u16,
    pub tls: String,
    pub user: Option<String>,
    pub password_env: Option<String>,
    pub from: String,
    pub timeout: u64,
}

pub(crate) fn from_config(cfg: &Value) -> Smtp {
    let port = cfg["port"].as_u64().unwrap_or(587) as u16;
    Smtp {
        host: cfg["host"].as_str().unwrap_or("").to_string(),
        port,
        tls: cfg["tls"].as_str().map(String::from).unwrap_or_else(|| if port == 465 { "implicit".into() } else if port == 25 { "none".into() } else { "starttls".into() }),
        user: cfg["user"].as_str().map(String::from),
        password_env: cfg["passwordEnv"].as_str().map(String::from),
        from: cfg["from"].as_str().or(cfg["user"].as_str()).unwrap_or("").to_string(),
        timeout: cfg["timeoutSeconds"].as_u64().unwrap_or(30),
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn base64(data: &[u8]) -> String {
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// RFC 5322 date in UTC: `Mon, 09 Nov 2026 14:05:00 +0000`.
fn rfc_date(secs: i64) -> String {
    let (y, m, d) = hitos_core::calendar::civil_from_days(secs.div_euclid(86400));
    let wd = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][secs.div_euclid(86400).rem_euclid(7) as usize];
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m - 1) as usize];
    let t = secs.rem_euclid(86400);
    format!("{wd}, {d:02} {mon} {y} {:02}:{:02}:{:02} +0000", t / 3600, t / 60 % 60, t % 60)
}

/// UTF-8 message ready for DATA: headers, base64 body and CRLF lines.
pub(crate) fn message(from: &str, to: &[String], subject: &str, body: &str, key: &str, now: i64) -> String {
    let body64: Vec<String> = base64(body.as_bytes()).as_bytes().chunks(76).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    format!(
        "From: {from}\r\nTo: {}\r\nSubject: =?UTF-8?B?{}?=\r\nDate: {}\r\nMessage-ID: <{key}@hitos>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        to.join(", "),
        base64(subject.as_bytes()),
        rfc_date(now),
        body64.join("\r\n")
    )
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

struct Session {
    r: BufReader<Box<dyn Stream>>,
}

impl Session {
    fn reply(&mut self) -> Result<(u16, String), Msg> {
        let mut text = String::new();
        loop {
            let mut line = String::new();
            if self.r.read_line(&mut line).map_err(raw)? == 0 {
                return Err(msg!("rt.smtp.closed"));
            }
            text.push_str(&line);
            // `250-…` continues; `250 …` ends.
            if line.len() < 4 || line.as_bytes()[3] != b'-' {
                let code = line.get(..3).and_then(|c| c.parse().ok()).unwrap_or(0);
                return Ok((code, text));
            }
        }
    }
    fn cmd(&mut self, line: &str, ok: &[u16]) -> Result<String, Msg> {
        let w = self.r.get_mut();
        w.write_all(line.as_bytes()).and_then(|_| w.write_all(b"\r\n")).and_then(|_| w.flush()).map_err(raw)?;
        let (code, text) = self.reply()?;
        if !ok.contains(&code) {
            // The password does not appear in the error: AUTH is shown without arguments.
            let shown = if line.starts_with("AUTH") { "AUTH" } else { line };
            return Err(msg!("rt.smtp.refused", command = shown, reply = text.trim()));
        }
        Ok(text)
    }
}

fn tls(host: &str, tcp: TcpStream) -> Result<Box<dyn Stream>, Msg> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let cfg = rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(raw)?;
    let conn = rustls::ClientConnection::new(Arc::new(cfg), name).map_err(raw)?;
    Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
}

impl Smtp {
    fn send(&self, to: &[String], subject: &str, body: &str, key: &str) -> Result<(), Msg> {
        let tcp = TcpStream::connect((self.host.as_str(), self.port)).map_err(raw)?;
        tcp.set_read_timeout(Some(Duration::from_secs(self.timeout))).map_err(raw)?;
        tcp.set_write_timeout(Some(Duration::from_secs(self.timeout))).map_err(raw)?;
        let first: Box<dyn Stream> = if self.tls == "implicit" { tls(&self.host, tcp.try_clone().map_err(raw)?)? } else { Box::new(tcp.try_clone().map_err(raw)?) };
        let mut s = Session { r: BufReader::new(first) };
        let (code, text) = s.reply()?;
        if code != 220 {
            return Err(msg!("rt.smtp.refused", command = "connect", reply = text.trim()));
        }
        s.cmd("EHLO hitos", &[250])?;
        if self.tls == "starttls" {
            s.cmd("STARTTLS", &[220])?;
            s = Session { r: BufReader::new(tls(&self.host, tcp)?) };
            s.cmd("EHLO hitos", &[250])?;
        }
        if let Some(user) = &self.user {
            let var = self.password_env.as_deref().ok_or_else(|| msg!("rt.smtp.no_password"))?;
            let pass = std::env::var(var).map_err(|_| msg!("rt.env.missing", var = var))?;
            s.cmd(&format!("AUTH PLAIN {}", base64(format!("\0{user}\0{pass}").as_bytes())), &[235])?;
        }
        s.cmd(&format!("MAIL FROM:<{}>", self.from), &[250])?;
        for t in to {
            s.cmd(&format!("RCPT TO:<{t}>"), &[250, 251])?;
        }
        s.cmd("DATA", &[354])?;
        let mut data = message(&self.from, to, subject, body, key, crate::now_secs());
        // A line starting with `.` is doubled (RFC 5321 §4.5.2).
        data = data.replace("\r\n.", "\r\n..");
        s.cmd(&format!("{data}."), &[250])?;
        let _ = s.cmd("QUIT", &[221]);
        Ok(())
    }
}

fn recipients(input: &Value) -> Vec<String> {
    input["to"].as_str().unwrap_or("").split([',', ';']).map(str::trim).filter(|s| s.contains('@')).map(String::from).collect()
}

impl Connector for Smtp {
    fn validate(&self, action: &str, input: &Value) -> Result<(), Msg> {
        if action != "email.send" {
            return Err(msg!("rt.smtp.only_email", action = action));
        }
        if self.host.is_empty() || self.from.is_empty() {
            return Err(msg!("rt.smtp.config"));
        }
        if recipients(input).is_empty() {
            return Err(msg!("rt.outbox.needs_to"));
        }
        Ok(())
    }
    fn dry_run(&self, _: &str, input: &Value) -> Msg {
        msg!("rt.smtp.dry", to = recipients(input).join(", "), host = &self.host)
    }
    fn execute(&self, _: &str, envelope: &Value, key: &str, _: &Ctx) -> Result<Value, Msg> {
        let input = &envelope["input"];
        let to = recipients(input);
        self.send(&to, input["subject"].as_str().unwrap_or("Hitos"), input["body"].as_str().unwrap_or(""), key)?;
        Ok(json!({"sent": to}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn base64_y_fecha() {
        assert_eq!(base64(b"Hitos"), "SGl0b3M=");
        assert_eq!(base64(b"\0ana\0x"), "AGFuYQB4");
        assert_eq!(rfc_date(0), "Thu, 01 Jan 1970 00:00:00 +0000");
    }

    #[test]
    fn envia_a_un_rele_local() {
        // A minimal SMTP server without TLS that accepts everything and stores what it receives.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut w = s;
            let mut got = String::new();
            w.write_all(b"220 hola\r\n").unwrap();
            let mut data = false;
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                got.push_str(&line);
                if data {
                    if line == ".\r\n" {
                        data = false;
                        w.write_all(b"250 ok\r\n").unwrap();
                    }
                    continue;
                }
                let reply: &[u8] = match &line[..4] {
                    "EHLO" => b"250-hola\r\n250 AUTH PLAIN\r\n",
                    "DATA" => {
                        data = true;
                        b"354 go\r\n"
                    }
                    "QUIT" => {
                        w.write_all(b"221 bye\r\n").unwrap();
                        break;
                    }
                    _ => b"250 ok\r\n",
                };
                w.write_all(reply).unwrap();
            }
            got
        });
        let s = Smtp { host: "127.0.0.1".into(), port, tls: "none".into(), user: None, password_env: None, from: "hitos@obra.test".into(), timeout: 5 };
        s.send(&["ana@obra.test".into()], "Fin atrasado", "El fin pasa al 20.\n.Línea con punto", "k1").unwrap();
        let got = h.join().unwrap();
        assert!(got.contains("MAIL FROM:<hitos@obra.test>"));
        assert!(got.contains("RCPT TO:<ana@obra.test>"));
        assert!(got.contains("Subject: =?UTF-8?B?"));
        assert!(got.contains("Message-ID: <k1@hitos>"));
    }
}
