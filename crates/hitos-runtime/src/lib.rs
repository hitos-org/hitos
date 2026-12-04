// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Local trigger runtime. Unlike the core, here there is disk, network and clock.
//! State lives outside the plan, in `<folder>/<project id>/`, so copying a `.hitos`
//! does not copy activations, approvals or credentials:
//!   triggers.json    revision and state of each trigger (active / paused)
//!   snapshot.hitos     last processed state of the plan
//!   events.jsonl     log of received events
//!   runs.json        run queue and audit
//!   connectors.json  plan alias → local configuration; secrets come from environment variables
//!   tasks/           tasks delivered to agents (`hitos.agent.task`)
//!   results/         results received from agents, as they arrived
//!   proposals/       proposal inbox with impact computed by the engine
//!   reports/         reviewer reports (the result's `report`), already sanitized

pub mod agents;
pub mod history;
pub mod secret;
mod smtp;
pub mod update;
pub mod i18n;

use hitos_core::calendar::civil_from_days;
use hitos_core::{events, input_hash, msg, parse_plan, triggers, Lang, Msg};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MAX_ATTEMPTS: i64 = 3;

/// Wait between checks when an action needs the report of an asynchronous agent that has not arrived yet.
const REPORT_WAIT_SECS: i64 = 300;

/// Signature of a review run: the actions and their aliases, if any is a reviewer `agent.run`.
/// Two runs with the same signature on the same plan revision request the same review.
fn review_signature(actions: &Value) -> Option<String> {
    let list = actions.as_array()?;
    list.iter().any(|a| a["action"] == "agent.run" && a["input"]["role"] == "reviewer").then(|| {
        list.iter().map(|a| format!("{}@{}", a["action"].as_str().unwrap_or(""), a["connector"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(",")
    })
}

/// What is missing to attach the agent's report to an action (`"include": "report"`).
enum ReportWait {
    /// The asynchronous agent can still reply until `deadline`.
    Pending(String),
    Error(Msg),
}

impl Runtime {
    /// The report of the `agent.run` preceding action `n` of run `run`. Without a report, at least the
    /// result's `summary`.
    fn report_for(&self, run: &Value, n: usize) -> Result<Value, ReportWait> {
        let actions = run["actions"].as_array().cloned().unwrap_or_default();
        let k = (0..n).rev().find(|k| actions[*k]["action"] == "agent.run").ok_or(ReportWait::Error(msg!("rt.report.no_agent")))?;
        let res = &run["results"][k]["result"];
        if res["report"].is_object() {
            return Ok(res["report"].clone());
        }
        if res["async"] != true {
            return Ok(json!({"summary": res["summary"].as_str().unwrap_or("")}));
        }
        let task = res["taskId"].as_str().unwrap_or("");
        if let Ok(r) = self.report(task).map(|r| r["report"].clone()).and_then(|r| if r.is_object() { Ok(r) } else { Err(String::new()) }) {
            return Ok(r);
        }
        let got = self.read(&format!("results/{task}.json"), Value::Null);
        if !got.is_null() {
            return Ok(json!({"summary": got["result"]["summary"].as_str().unwrap_or("")}));
        }
        let deadline = self.task(task).and_then(|t| t["limits"]["deadline"].as_str().map(String::from)).unwrap_or_default();
        if deadline.as_str() > iso(now_secs()).as_str() {
            Err(ReportWait::Pending(deadline))
        } else {
            Err(ReportWait::Error(msg!("rt.report.never_arrived", task = task)))
        }
    }
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Local config folder of this user: %APPDATA%\hitos, $XDG_CONFIG_HOME/hitos or ~/.config/hitos.
pub fn config_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    env("APPDATA").or_else(|| env("XDG_CONFIG_HOME")).or_else(|| env("HOME").map(|h| h.join(".config"))).map(|d| d.join("hitos"))
}

/// This user's connectors on this computer, shared by every plan (`connectors.json` in the config folder).
pub fn user_connectors_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("connectors.json"))
}

/// UTC instant in ISO 8601 (`2026-11-03T17:45:12Z`).
pub fn iso(secs: i64) -> String {
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    let r = secs.rem_euclid(86400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", r / 3600, r / 60 % 60, r % 60)
}

fn short(s: &str) -> &str {
    s.get(..12).unwrap_or(s)
}

/// HMAC-SHA256 (RFC 2104), to sign webhooks with no other dependency.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let (mut ipad, mut opad) = (k, k);
    ipad.iter_mut().for_each(|b| *b ^= 0x36);
    opad.iter_mut().for_each(|b| *b ^= 0x5c);
    let inner = Sha256::new().chain_update(ipad).chain_update(msg).finalize();
    Sha256::new().chain_update(opad).chain_update(inner).finalize().into()
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Trims a text to `max` bytes without splitting a character.
pub(crate) fn clip(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

pub(crate) struct ProcOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a program without a shell: arguments arrive as is, so plan data is never interpreted
/// as a command. If it does not finish within `timeout` seconds, it is killed.
/// On Windows, `Command` only looks for `.exe` in the PATH; tools installed with npm are `.cmd`
/// (e.g. `claude.cmd`). Rust escapes the arguments of a `.cmd` and rejects those it cannot pass safely.
pub(crate) fn resolve(program: &str) -> String {
    if !cfg!(windows) || Path::new(program).extension().is_some() || program.contains(['/', '\\']) {
        return program.to_string();
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&paths) {
        for ext in ["exe", "cmd", "bat"] {
            let p = dir.join(format!("{program}.{ext}"));
            if p.is_file() {
                return p.display().to_string();
            }
        }
    }
    program.to_string()
}

/// Library or system error, not translated.
pub(crate) fn raw(e: impl std::fmt::Display) -> Msg {
    Msg::text(e.to_string())
}

pub(crate) fn run_process(program: &str, args: &[String], stdin: Option<&str>, cwd: Option<&Path>, env: &[(&str, String)], timeout: u64) -> Result<ProcOutput, Msg> {
    let mut cmd = Command::new(resolve(program));
    cmd.args(args).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| msg!("rt.proc.spawn_failed", program = program, error = e))?;
    // Input and outputs on separate threads: a program that writes a lot doesn't block waiting for us to read.
    if let (Some(text), Some(mut w)) = (stdin, child.stdin.take()) {
        let text = text.to_string();
        std::thread::spawn(move || {
            let _ = w.write_all(text.as_bytes());
        });
    }
    let pipe = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = vec![];
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).into_owned()
        })
    };
    let out = pipe(child.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let err = pipe(child.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(raw)? {
            break s;
        }
        if start.elapsed() > Duration::from_secs(timeout) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(msg!("rt.proc.timeout", program = program, seconds = timeout));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(ProcOutput { code: status.code(), stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

// ---------- Connectors ----------

/// What a connector may need from the run: the plan, the run and the action index.
pub(crate) struct Ctx<'a> {
    pub rt: &'a Runtime,
    pub doc: &'a Value,
    pub run: &'a Value,
    pub index: usize,
}

/// Connector contract: validate, simulate and execute with an idempotency key.
pub(crate) trait Connector {
    fn validate(&self, action: &str, input: &Value) -> Result<(), Msg>;
    fn dry_run(&self, action: &str, input: &Value) -> Msg;
    fn execute(&self, action: &str, envelope: &Value, key: &str, ctx: &Ctx) -> Result<Value, Msg>;
}

struct Outbox {
    dir: PathBuf,
}

impl Connector for Outbox {
    fn validate(&self, action: &str, input: &Value) -> Result<(), Msg> {
        if action == "email.send" && input["to"].as_str().is_none_or(str::is_empty) {
            return Err(msg!("rt.outbox.needs_to"));
        }
        Ok(())
    }
    fn dry_run(&self, action: &str, _: &Value) -> Msg {
        msg!("rt.outbox.dry", action = action, dir = self.dir.display())
    }
    fn execute(&self, action: &str, envelope: &Value, key: &str, _: &Ctx) -> Result<Value, Msg> {
        fs::create_dir_all(&self.dir).map_err(raw)?;
        let path = self.dir.join(format!("{}-{}.json", short(key), action.replace('.', "-")));
        // Idempotent: if already written with this key, it is not repeated.
        if !path.exists() {
            fs::write(&path, serde_json::to_string_pretty(envelope).unwrap()).map_err(raw)?;
        }
        Ok(json!({"file": path.display().to_string()}))
    }
}

struct Webhook {
    url: String,
    secret_env: Option<String>,
    timeout: u64,
}

impl Connector for Webhook {
    fn validate(&self, _: &str, _: &Value) -> Result<(), Msg> {
        if !self.url.starts_with("http://") && !self.url.starts_with("https://") {
            return Err(msg!("rt.webhook.bad_url", url = &self.url));
        }
        if let Some(v) = &self.secret_env {
            if std::env::var(v).is_err() {
                return Err(msg!("rt.webhook.missing_secret", var = v));
            }
        }
        Ok(())
    }
    fn dry_run(&self, action: &str, _: &Value) -> Msg {
        if self.secret_env.is_some() {
            msg!("rt.webhook.dry_signed", action = action, url = &self.url)
        } else {
            msg!("rt.webhook.dry", action = action, url = &self.url)
        }
    }
    fn execute(&self, _: &str, envelope: &Value, key: &str, _: &Ctx) -> Result<Value, Msg> {
        let body = envelope.to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(self.timeout))).build().into();
        let mut req = agent.post(&self.url).header("Content-Type", "application/json").header("Idempotency-Key", key);
        if let Some(v) = &self.secret_env {
            let secret = std::env::var(v).map_err(|_| msg!("rt.env.missing", var = v))?;
            req = req.header("X-Hitos-Signature", &format!("sha256={}", hex(&hmac_sha256(secret.as_bytes(), body.as_bytes()))));
        }
        match req.send(body.as_bytes()) {
            Ok(r) => Ok(json!({"status": r.status().as_u16()})),
            Err(e) => Err(raw(e)),
        }
    }
}

/// `command.run`: a local program with fixed arguments. `{0}`, `{1}`… are replaced by `input.args`;
/// the plan only names the alias, never the program.
struct CommandRun {
    program: String,
    args: Vec<String>,
    timeout: u64,
    cwd: Option<PathBuf>,
}

impl CommandRun {
    fn argv(&self, input: &Value) -> Result<Vec<String>, Msg> {
        let given: Vec<String> = match &input["args"] {
            Value::Null => vec![],
            Value::Array(a) => a.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), String::from)).collect(),
            _ => return Err(msg!("rt.command.args_not_list")),
        };
        self.args
            .iter()
            .map(|t| {
                let mut out = String::new();
                let mut rest = t.as_str();
                while let Some(a) = rest.find('{') {
                    let close = rest[a..].find('}').map(|b| a + b);
                    let n = close.and_then(|b| rest[a + 1..b].parse::<usize>().ok());
                    match (close, n) {
                        (Some(b), Some(n)) => {
                            out.push_str(&rest[..a]);
                            out.push_str(given.get(n).ok_or_else(|| msg!("rt.command.missing_arg", arg = format!("{{{n}}}")))?);
                            rest = &rest[b + 1..];
                        }
                        _ => {
                            out.push_str(&rest[..=a]);
                            rest = &rest[a + 1..];
                        }
                    }
                }
                out.push_str(rest);
                Ok(out)
            })
            .collect()
    }
}

impl Connector for CommandRun {
    fn validate(&self, action: &str, input: &Value) -> Result<(), Msg> {
        if action != "command.run" {
            return Err(msg!("rt.command.only_run", action = action));
        }
        if self.program.is_empty() {
            return Err(msg!("rt.command.needs_program"));
        }
        self.argv(input).map(|_| ())
    }
    fn dry_run(&self, _: &str, input: &Value) -> Msg {
        msg!("rt.command.dry", program = &self.program, args = format!("{:?}", self.argv(input).unwrap_or_default()))
    }
    fn execute(&self, _: &str, envelope: &Value, key: &str, _: &Ctx) -> Result<Value, Msg> {
        let argv = self.argv(&envelope["input"])?;
        let env = [
            ("HITOS_IDEMPOTENCY_KEY", key.to_string()),
            ("HITOS_EVENT_TYPE", envelope["event"]["type"].as_str().unwrap_or("").to_string()),
            ("HITOS_PROJECT", envelope["project"].as_str().unwrap_or("").to_string()),
        ];
        let o = run_process(&self.program, &argv, None, self.cwd.as_deref(), &env, self.timeout)?;
        match o.code {
            Some(0) => Ok(json!({"exitCode": 0, "stdout": clip(&o.stdout, 4096)})),
            c => Err(msg!("rt.command.exit", program = &self.program, code = c.map_or("?".into(), |c| c.to_string()), stderr = clip(o.stderr.trim(), 500))),
        }
    }
}

pub(crate) fn connector(cfg: &Value, base: &Path, agent_lang: Lang) -> Result<Box<dyn Connector>, Msg> {
    if let Some(a) = agents::adapter(cfg, agent_lang)? {
        return Ok(a);
    }
    match cfg["type"].as_str() {
        Some("command") => Ok(Box::new(CommandRun {
            program: cfg["program"].as_str().unwrap_or("").to_string(),
            args: cfg["args"].as_array().into_iter().flatten().map(|v| v.as_str().map_or_else(|| v.to_string(), String::from)).collect(),
            timeout: cfg["timeoutSeconds"].as_u64().unwrap_or(60),
            cwd: cfg["cwd"].as_str().map(PathBuf::from),
        })),
        Some("smtp") => Ok(Box::new(smtp::from_config(cfg))),
        Some("outbox") => Ok(Box::new(Outbox { dir: base.join(cfg["dir"].as_str().unwrap_or("outbox")) })),
        Some("webhook") => Ok(Box::new(Webhook {
            url: cfg["url"].as_str().unwrap_or("").to_string(),
            secret_env: cfg["secretEnv"].as_str().map(String::from),
            timeout: cfg["timeoutSeconds"].as_u64().unwrap_or(10),
        })),
        Some(t) => Err(msg!("rt.connector.unavailable", kind = t)),
        None => Err(msg!("rt.connector.no_type")),
    }
}

// ---------- Runtime ----------

#[derive(Clone)]
pub struct Runtime {
    pub dir: PathBuf,
    /// Plan path and `--state` folder, to tell the agent how to open this plan's MCP server.
    pub plan_path: PathBuf,
    pub state: Option<PathBuf>,
    /// Language of texts for people (`pass` lines, notes, errors, MCP results).
    /// `open` takes it from `connectors.json` (`"lang"`), else `HITOS_LANG`, else English; the CLI can change it.
    pub lang: Lang,
    /// Language of agent instructions: `"agentLang"` or `"lang"` from `connectors.json`, else English.
    /// An agent can set its own with `"lang"` in its configuration.
    pub agent_lang: Lang,
}

/// Effective state of a trigger in this installation.
pub struct TriggerInfo {
    pub id: String,
    pub event: String,
    pub state: &'static str,
    pub note: String,
}

#[derive(Default)]
pub struct Pass {
    pub initialized: bool,
    pub events: usize,
    pub lines: Vec<String>,
}

impl Runtime {
    /// State folder: `--state` or `.hitos-runtime` next to the plan, with one subfolder per project.
    pub fn open(plan_path: &Path, doc: &Value, state: Option<&Path>) -> Result<Self, String> {
        let base = match state {
            Some(s) => s.to_path_buf(),
            None => plan_path.parent().unwrap_or(Path::new(".")).join(".hitos-runtime"),
        };
        let env = i18n::env_lang().unwrap_or(Lang::En);
        let id = doc["project"]["id"].as_str().ok_or_else(|| i18n::tr(env, &msg!("rt.open.needs_id")))?;
        let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let dir = base.join(safe);
        fs::create_dir_all(&dir).map_err(|e| i18n::tr(env, &msg!("rt.io.create_failed", path = dir.display(), error = e)))?;
        let mut rt = Self { dir, plan_path: plan_path.to_path_buf(), state: state.map(Path::to_path_buf), lang: env, agent_lang: Lang::En };
        let conns = rt.connectors();
        let lang_of = |k: &str| conns[k].as_str().and_then(Lang::parse);
        if let Some(l) = lang_of("lang") {
            rt.lang = l;
        }
        rt.agent_lang = lang_of("agentLang").or(lang_of("lang")).unwrap_or(Lang::En);
        Ok(rt)
    }

    /// A message in the people's language.
    pub fn text(&self, m: &Msg) -> String {
        i18n::tr(self.lang, m)
    }

    /// The user's connectors (shared by every plan) with this plan's on top: a plan alias wins over a
    /// user alias with the same name. Unit tests ignore the user's file.
    pub fn connectors(&self) -> Value {
        let user = if cfg!(test) { None } else { user_connectors_path().and_then(|p| fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) };
        let mut all = user.filter(Value::is_object).unwrap_or(json!({}));
        if let (Some(dst), Value::Object(plan)) = (all.as_object_mut(), self.read("connectors.json", json!({}))) {
            dst.extend(plan);
        }
        all
    }

    pub(crate) fn read(&self, name: &str, default: Value) -> Value {
        fs::read_to_string(self.dir.join(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(default)
    }

    pub(crate) fn write(&self, name: &str, v: &Value) -> Result<(), String> {
        // Atomic write: first to a temp file, then renamed.
        if let Some(p) = Path::new(name).parent() {
            fs::create_dir_all(self.dir.join(p)).map_err(|e| e.to_string())?;
        }
        let tmp = self.dir.join(format!("{name}.tmp"));
        fs::write(&tmp, serde_json::to_string_pretty(v).unwrap() + "\n").map_err(|e| e.to_string())?;
        fs::rename(&tmp, self.dir.join(name)).map_err(|e| e.to_string())
    }

    pub fn triggers(&self, doc: &Value) -> Vec<TriggerInfo> {
        let reviewed = self.read("triggers.json", json!({}));
        let (_, diags) = parse_plan(&hitos_core::reference::calculable(doc));
        doc["triggers"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, t)| {
                let id = t["id"].as_str().unwrap_or("").to_string();
                let event = t["on"]["event"].as_str().unwrap_or("").to_string();
                let prefix = format!("/triggers/{i}");
                let blocked: Vec<String> = diags.iter().filter(|d| d.path.starts_with(&prefix) && d.code.starts_with("Hitos-T")).map(|d| d.message(self.lang)).collect();
                let r = &reviewed[&id];
                let (state, note) = if !blocked.is_empty() {
                    ("blocked", blocked.join("; "))
                } else if r.is_null() {
                    ("imported", self.text(&msg!("rt.trigger.unreviewed")))
                } else if r["hash"] != input_hash(t) {
                    ("imported", self.text(&msg!("rt.trigger.changed")))
                } else if r["state"] == "active" {
                    ("active", self.text(&msg!("rt.trigger.activated", by = r["by"].as_str().unwrap_or("?"), at = r["at"].as_str().unwrap_or("?"))))
                } else {
                    ("paused", self.text(&msg!("rt.trigger.paused", by = r["by"].as_str().unwrap_or("?"))))
                };
                TriggerInfo { id, event, state, note }
            })
            .collect()
    }

    /// Activates or pauses a trigger as written now; if it changes later, it goes back to `imported`.
    pub fn set_trigger(&self, doc: &Value, id: &str, state: &str, by: &str) -> Result<(), String> {
        let t = doc["triggers"].as_array().into_iter().flatten().find(|t| t["id"] == id).ok_or_else(|| self.text(&msg!("rt.trigger.not_found", id = id)))?;
        if let Some(info) = self.triggers(doc).into_iter().find(|x| x.id == id && x.state == "blocked") {
            return Err(self.text(&msg!("rt.trigger.blocked", id = id, note = info.note)));
        }
        let mut all = self.read("triggers.json", json!({}));
        all[id] = json!({"state": state, "hash": input_hash(t), "by": by, "at": iso(now_secs())});
        self.write("triggers.json", &all)
    }

    pub fn runs(&self) -> Vec<Value> {
        self.read("runs.json", json!([])).as_array().cloned().unwrap_or_default()
    }

    /// Approves or rejects a run awaiting approval. A unique prefix of its id is enough.
    pub fn decide(&self, run: &str, approve: bool, by: &str) -> Result<String, String> {
        let mut runs = self.runs();
        let found: Vec<usize> = (0..runs.len()).filter(|i| runs[*i]["id"].as_str().is_some_and(|x| x.starts_with(run))).collect();
        let [i] = found[..] else { return Err(self.text(&msg!("rt.decide.matches", count = found.len(), run = run))) };
        if runs[i]["status"] != "awaiting_approval" {
            return Err(self.text(&msg!("rt.decide.not_awaiting", status = runs[i]["status"].as_str().unwrap_or("?"))));
        }
        let now = iso(now_secs());
        runs[i]["status"] = json!(if approve { "pending" } else { "rejected" });
        runs[i][if approve { "approvedBy" } else { "rejectedBy" }] = json!(by);
        runs[i]["updatedAt"] = json!(now);
        let id = runs[i]["id"].as_str().unwrap_or("").to_string();
        self.write("runs.json", &Value::Array(runs))?;
        Ok(id)
    }

    /// One pass: detect, record, select, evaluate, deduplicate, enqueue and execute what is due.
    /// With `dry_run` it writes nothing and calls no one: it says what it would do.
    /// With `retry_now`, pending failures are retried without waiting their turn.
    pub fn pass(&self, doc: &Value, dry_run: bool, retry_now: bool) -> Result<Pass, String> {
        let mut out = Pass::default();
        let now = now_secs();
        let mut clean = doc.clone();
        clean.as_object_mut().ok_or_else(|| self.text(&msg!("rt.pass.not_object")))?.shift_remove("computed");

        let Some(snapshot) = fs::read_to_string(self.dir.join("snapshot.hitos")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            // Opening a plan never executes: the first pass only sets the starting point.
            out.initialized = true;
            out.lines.push(self.text(&msg!("rt.pass.first")));
            if !dry_run {
                self.write("snapshot.hitos", &clean)?;
            }
            return Ok(out);
        };

        let mut runs = self.runs();
        if input_hash(&snapshot) != input_hash(&clean) {
            let evs = events::detect(&snapshot, &clean).map_err(|d| d.iter().map(|x| format!("{} {}", x.code, x.message(self.lang))).collect::<Vec<_>>().join("; "))?;
            out.events = evs.len();
            if !dry_run {
                let mut log = fs::OpenOptions::new().create(true).append(true).open(self.dir.join("events.jsonl")).map_err(|e| e.to_string())?;
                for e in &evs {
                    let mut e = e.clone();
                    e["time"] = json!(iso(now));
                    writeln!(log, "{e}").map_err(|e| e.to_string())?;
                }
            }
            let states: Map<String, Value> = self.triggers(doc).into_iter().map(|t| (t.id, json!(t.state))).collect();
            // A review looks at the whole plan: several events in the same batch request just one.
            let mut reviews: Vec<String> = vec![];
            for a in triggers::simulate(&clean, &evs, self.lang) {
                let tid = a["trigger"].as_str().unwrap_or("");
                let subject = a["event"]["subject"].as_str().map_or_else(|| self.text(&msg!("rt.pass.project")), String::from);
                let what = format!("{tid} ← {} {subject}", a["event"]["type"].as_str().unwrap_or(""));
                match (states.get(tid).and_then(Value::as_str), a["status"].as_str()) {
                    (_, Some("skipped")) => continue,
                    (Some("active"), Some("blocked")) => out.lines.push(self.text(&msg!("rt.pass.blocked", what = &what, reason = a["reason"].as_str().unwrap_or("")))),
                    (Some("active"), Some(st)) => {
                        let key = a["idempotencyKey"].as_str().unwrap_or("");
                        if runs.iter().any(|r| r["id"] == key) {
                            out.lines.push(self.text(&msg!("rt.pass.duplicate", what = &what)));
                            continue;
                        }
                        if let Some(sig) = review_signature(&a["actions"]) {
                            if reviews.contains(&sig) {
                                out.lines.push(self.text(&msg!("rt.pass.review_coalesced", what = &what)));
                                continue;
                            }
                            reviews.push(sig);
                        }
                        let line = if st == "awaiting_approval" {
                            msg!("rt.pass.new_run_approval", what = &what, run = short(key))
                        } else {
                            msg!("rt.pass.new_run_queued", what = &what, run = short(key))
                        };
                        out.lines.push(self.text(&line));
                        // The run stores the full event: an agent's task needs it.
                        let full = evs.iter().find(|e| e["id"] == a["event"]["id"]).unwrap_or(&a["event"]);
                        runs.push(json!({"id": key, "trigger": tid, "event": full, "status": st, "actions": a["actions"],
                            "results": [], "attempts": 0, "createdAt": iso(now), "updatedAt": iso(now), "revision": input_hash(&clean)}));
                    }
                    (s, _) => {
                        let state = match s {
                            Some("imported") => msg!("rt.state.imported"),
                            Some("paused") => msg!("rt.state.paused"),
                            Some("blocked") => msg!("rt.state.blocked"),
                            Some(other) => Msg::text(other),
                            None => msg!("rt.state.absent"),
                        };
                        out.lines.push(self.text(&msg!("rt.pass.inactive", what = &what, state = state)))
                    }
                }
            }
        }

        // Queue: pending items and due retries.
        let conns = self.connectors();
        for r in runs.iter_mut() {
            let due = r["status"] == "pending" || (r["status"] == "failed" && (retry_now || r["nextAttemptAt"].as_i64().is_some_and(|t| t <= now)));
            if !due {
                continue;
            }
            let id = r["id"].as_str().unwrap_or("").to_string();
            let mut error = None;
            let mut waiting = None;
            let actions = r["actions"].as_array().cloned().unwrap_or_default();
            for (n, act) in actions.iter().enumerate() {
                if r["results"][n]["ok"] == true {
                    continue;
                }
                let (name, alias) = (act["action"].as_str().unwrap_or(""), act["connector"].as_str().unwrap_or(""));
                let mut input = if act["input"].is_null() { json!({}) } else { act["input"].clone() };
                // `"include": "report"`: the action carries the report of this run's previous agent.run.
                if input["include"] == "report" && !dry_run {
                    match self.report_for(r, n) {
                        Ok(rep) => {
                            if name == "email.send" {
                                let text = agents::report_text(&rep, self.lang);
                                let body = input["body"].as_str().filter(|b| !b.is_empty()).map_or(text.clone(), |b| format!("{b}\n\n{text}"));
                                input["body"] = json!(body);
                            }
                            input["report"] = rep;
                        }
                        Err(ReportWait::Pending(deadline)) => {
                            waiting = Some(deadline);
                            break;
                        }
                        Err(ReportWait::Error(e)) => {
                            error = Some(format!("{name}: {}", self.text(&e)));
                            break;
                        }
                    }
                }
                if name == "plan.propose" {
                    // Does not leave the machine: records the proposals from this same run's agent.run.
                    if dry_run {
                        out.lines.push(format!("  {}", self.text(&msg!("rt.pass.propose_dry", run = short(&id)))));
                        continue;
                    }
                    let linked = agents::linked_proposals(self, r, n);
                    out.lines.push(format!("  {} plan.propose: {}", short(&id), linked["note"].as_str().unwrap_or("")));
                    let mut results = r["results"].as_array().cloned().unwrap_or_default();
                    results.resize(actions.len(), Value::Null);
                    results[n] = json!({"ok": true, "at": iso(now), "result": linked});
                    r["results"] = Value::Array(results);
                    continue;
                }
                let res = conns
                    .get(alias)
                    .filter(|c| c.is_object())
                    .ok_or_else(|| msg!("rt.pass.connector_missing", alias = alias, file = self.dir.join("connectors.json").display()))
                    .and_then(|c| connector(c, &self.dir, self.agent_lang))
                    .and_then(|c| c.validate(name, &input).map(|_| c));
                let c = match res {
                    Ok(c) => c,
                    Err(e) => {
                        error = Some(format!("{name}: {}", self.text(&e)));
                        break;
                    }
                };
                if dry_run {
                    out.lines.push(format!("  {} {name}: {}", short(&id), self.text(&c.dry_run(name, &input))));
                    continue;
                }
                let envelope = json!({"project": doc["project"]["id"], "trigger": r["trigger"], "event": r["event"],
                    "action": name, "input": input, "idempotencyKey": format!("{id}-{n}")});
                let ctx = Ctx { rt: self, doc: &clean, run: &*r, index: n };
                match c.execute(name, &envelope, &format!("{id}-{n}"), &ctx) {
                    Ok(v) => {
                        let extra = v["note"].as_str().map_or(String::new(), |t| format!(": {t}"));
                        out.lines.push(format!("  {}", self.text(&msg!("rt.pass.done", run = short(&id), action = name, alias = alias, extra = extra))));
                        let mut results = r["results"].as_array().cloned().unwrap_or_default();
                        results.resize(actions.len(), Value::Null);
                        results[n] = json!({"ok": true, "at": iso(now), "result": v});
                        r["results"] = Value::Array(results);
                    }
                    Err(e) => {
                        error = Some(format!("{name}: {}", self.text(&e)));
                        break;
                    }
                }
            }
            if dry_run {
                if let Some(e) = error {
                    out.lines.push(format!("  {}", self.text(&msg!("rt.pass.would_fail", run = short(&id), error = e))));
                }
                continue;
            }
            r["updatedAt"] = json!(iso(now));
            if let Some(deadline) = waiting {
                // Does not count as an attempt: the agent still has time to reply.
                r["status"] = json!("failed");
                r["nextAttemptAt"] = json!(now + REPORT_WAIT_SECS);
                out.lines.push(format!("  {}", self.text(&msg!("rt.pass.report_waiting", run = short(&id), deadline = deadline, minutes = REPORT_WAIT_SECS / 60))));
                continue;
            }
            match error {
                None => r["status"] = json!("succeeded"),
                Some(e) => {
                    let n = r["attempts"].as_i64().unwrap_or(0) + 1;
                    r["attempts"] = json!(n);
                    r["lastError"] = json!(e);
                    if n >= MAX_ATTEMPTS {
                        r["status"] = json!("dead_letter");
                        out.lines.push(format!("  {}", self.text(&msg!("rt.pass.dead_letter", run = short(&id), n = n, error = e))));
                    } else {
                        // Exponential backoff: 1, 2, 4… minutes.
                        let wait = 60 * (1 << (n - 1));
                        r["status"] = json!("failed");
                        r["nextAttemptAt"] = json!(now + wait);
                        out.lines.push(format!("  {}", self.text(&msg!("rt.pass.retry", run = short(&id), n = n, max = MAX_ATTEMPTS, minutes = wait / 60, error = e))));
                    }
                }
            }
        }
        if !dry_run {
            self.write("runs.json", &Value::Array(runs))?;
            self.write("snapshot.hitos", &clean)?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;

    /// Python interpreter for tests that spawn one: `python3` or `python`, whichever runs
    /// (ubuntu-latest may only have `python3`; Windows usually only `python`).
    pub(crate) fn python() -> &'static str {
        static P: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
        P.get_or_init(|| {
            let order: [&'static str; 2] = if cfg!(windows) { ["python", "python3"] } else { ["python3", "python"] };
            let runs = |p: &str| Command::new(p).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
            order.into_iter().find(|p| runs(p)).unwrap_or(order[0])
        })
    }

    #[test]
    fn token_aleatorio_de_32_hex() {
        let (a, b) = (agents::new_token(), agents::new_token());
        assert!(a.len() == 32 && a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    fn test_rt() -> Runtime {
        Runtime { dir: PathBuf::new(), plan_path: PathBuf::new(), state: None, lang: Lang::En, agent_lang: Lang::En }
    }

    #[test]
    fn idioma_de_connectors_json_y_lineas_traducidas() {
        let dir = std::env::temp_dir().join(format!("hitos-rt-lang-{}-{}", std::process::id(), now_secs()));
        let doc = json!({"hitos": "0.1", "project": {"id": "p", "start": "2027-01-04"}, "items": [], "links": []});
        let rt = Runtime::open(Path::new("x.hitos"), &doc, Some(&dir)).unwrap();
        rt.write("connectors.json", &json!({"lang": "de-DE"})).unwrap();
        let mut rt = Runtime::open(Path::new("x.hitos"), &doc, Some(&dir)).unwrap();
        assert_eq!((rt.lang, rt.agent_lang), (Lang::De, Lang::De));
        assert!(rt.pass(&doc, true, false).unwrap().lines[0].starts_with("Erster Durchlauf"));
        rt.lang = Lang::Es;
        assert!(rt.pass(&doc, true, false).unwrap().lines[0].starts_with("Primera pasada"));
        rt.lang = Lang::En;
        assert!(rt.pass(&doc, true, false).unwrap().lines[0].starts_with("First pass"));
        assert_eq!(rt.set_trigger(&doc, "X", "active", "t").unwrap_err(), "Trigger X does not exist");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn primera_pasada_sin_ejecutar_y_tres_fallos_a_dead_letter() {
        let dir = std::env::temp_dir().join(format!("hitos-rt-{}-{}", std::process::id(), now_secs()));
        let before = json!({"hitos": "0.1", "project": {"id": "p", "start": "2027-01-04"},
            "items": [{"id": "A", "type": "task", "duration": "P1D"}], "links": [],
            "triggers": [{"id": "T", "on": {"event": "hitos.project.finish_changed"}, "do": [{"action": "webhook.call", "connector": "w"}]}]});
        let mut after = before.clone();
        after["items"][0]["duration"] = json!("P2D");
        let rt = Runtime::open(Path::new("x.hitos"), &before, Some(&dir)).unwrap();
        // Closed port: the connection is refused immediately.
        rt.write("connectors.json", &json!({"w": {"type": "webhook", "url": "http://127.0.0.1:9/", "timeoutSeconds": 2}})).unwrap();
        assert!(rt.pass(&before, false, false).unwrap().initialized);
        // Not activated, the trigger does nothing.
        rt.pass(&after, false, false).unwrap();
        assert!(rt.runs().is_empty());
        rt.set_trigger(&before, "T", "active", "prueba").unwrap();
        rt.pass(&before, false, false).unwrap();
        rt.pass(&after, false, false).unwrap();
        assert_eq!(rt.runs()[0]["status"], "failed");
        rt.pass(&after, false, true).unwrap();
        rt.pass(&after, false, true).unwrap();
        assert_eq!(rt.runs()[0]["status"], "dead_letter");
        assert_eq!(rt.runs()[0]["attempts"], 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn command_sin_shell_sustituye_argumentos_y_falla_con_codigo() {
        let code = "import sys, os; print(sys.argv[1:], os.environ['HITOS_IDEMPOTENCY_KEY']); sys.exit(int(sys.argv[3]))";
        let c = connector(&json!({"type": "command", "program": python(), "args": ["-c", code, "--evento", "{0}", "{1}"], "timeoutSeconds": 30}), Path::new("."), Lang::En).unwrap();
        let rt = test_rt();
        let ctx = Ctx { rt: &rt, doc: &Value::Null, run: &Value::Null, index: 0 };
        // Data with metacharacters arrives as a single argument, uninterpreted.
        let env = |a: &str, b: &str| json!({"project": "p", "event": {"type": "x"}, "input": {"args": [a, b]}});
        let ok = c.execute("command.run", &env("T1 & echo hola", "0"), "k-1", &ctx).unwrap();
        assert_eq!(ok["stdout"].as_str().unwrap().trim(), "['--evento', 'T1 & echo hola', '0'] k-1");
        let e = c.execute("command.run", &env("T1", "3"), "k-1", &ctx).unwrap_err();
        assert_eq!(e.key, "rt.command.exit");
        assert!(i18n::tr(Lang::En, &e).contains("exited with code 3"));
        assert!(i18n::tr(Lang::Es, &e).contains("terminó con código 3"));
        assert!(i18n::tr(Lang::De, &e).contains("mit Code 3 beendet"));
        assert!(c.validate("command.run", &json!({"args": ["solo uno"]})).is_err());
        assert!(c.validate("webhook.call", &json!({})).is_err());
    }

    #[test]
    fn hmac_rfc4231_caso_2() {
        assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn iso_utc() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_793_726_916), "2026-11-03T17:28:36Z");
    }

    #[test]
    fn webhook_firma_y_envia_la_clave() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/hook", l.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut headers = vec![];
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                headers.push(line.trim().to_lowercase());
            }
            let len: usize = headers.iter().find_map(|h| h.strip_prefix("content-length: ")).unwrap().parse().unwrap();
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            (&s).write_all(b"HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\n\r\n").unwrap();
            (headers, body)
        });
        std::env::set_var("HITOS_TEST_SECRET", "s3cr3t");
        let w = Webhook { url, secret_env: Some("HITOS_TEST_SECRET".into()), timeout: 5 };
        w.validate("webhook.call", &json!({})).unwrap();
        let rt = test_rt();
        let ctx = Ctx { rt: &rt, doc: &Value::Null, run: &Value::Null, index: 0 };
        let res = w.execute("webhook.call", &json!({"a": 1}), "k-0", &ctx).unwrap();
        assert_eq!(res["status"], 202);
        let (headers, body) = server.join().unwrap();
        assert!(headers.contains(&"idempotency-key: k-0".to_string()));
        let sig = format!("x-hitos-signature: sha256={}", hex(&hmac_sha256(b"s3cr3t", &body)));
        assert!(headers.contains(&sig));
    }
}
