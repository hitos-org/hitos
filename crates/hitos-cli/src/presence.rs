// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Who I am, who owns the plan and who is editing it (§5.5). These are agreements between people, not
//! permissions: whoever can write the file can change it. The owner goes in the plan (`project.owner`);
//! the ongoing edit, in `<file>.lock` alongside, never inside the `.hitos`.

use serde_json::{json, Value};
use std::path::PathBuf;

/// A `.lock` not renewed for longer than this is considered abandoned.
const STALE_SECS: i64 = 600;

/// Local config folder: %APPDATA%\hitos, $XDG_CONFIG_HOME/hitos or ~/.config/hitos.
fn config_dir() -> Option<PathBuf> {
    hitos_runtime::config_dir()
}

/// The name you go by (`hitos user "Ana Pérez"`), if you saved it.
pub fn user_name() -> Option<String> {
    let t = std::fs::read_to_string(config_dir()?.join("user.txt")).ok()?;
    Some(t.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn set_user_name(name: &str) -> Result<PathBuf, String> {
    let dir = config_dir().ok_or_else(|| "no config folder".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join("user.txt");
    crate::write_atomic(&p, name.trim().to_string() + "\n").map_err(|e| e.to_string())?;
    Ok(p)
}

pub fn host() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "?".into())
}

/// Same name, ignoring case and extra spaces.
pub fn same_person(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    n(a) == n(b)
}

pub fn lock_path(file: &str) -> PathBuf {
    PathBuf::from(format!("{file}.lock"))
}

/// `2026-11-05T10:32:45Z` → seconds since 1970.
fn parse_iso(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |a: usize, z: usize| s.get(a..z)?.parse::<i64>().ok();
    let days = hitos_core::calendar::days_from_civil(n(0, 4)?, n(5, 7)?, n(8, 10)?);
    Some(days * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}

pub struct Lock {
    pub user: String,
    pub host: String,
    pub since: String,
    heartbeat: i64,
}

pub fn read_lock(file: &str) -> Option<Lock> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(lock_path(file)).ok()?).ok()?;
    Some(Lock {
        user: v["user"].as_str().unwrap_or("?").into(),
        host: v["host"].as_str().unwrap_or("?").into(),
        since: v["since"].as_str().unwrap_or("").into(),
        heartbeat: v["heartbeat"].as_str().and_then(parse_iso).unwrap_or(0),
    })
}

pub fn write_lock(file: &str, me: &str, since: &str) -> std::io::Result<()> {
    let now = hitos_runtime::iso(hitos_runtime::now_secs());
    let v = json!({"user": me, "host": host(), "since": since, "heartbeat": now});
    crate::write_atomic(lock_path(file), serde_json::to_string_pretty(&v).unwrap() + "\n")
}

/// Removes the `.lock` only if it belongs to this person on this computer.
pub fn remove_lock(file: &str, me: &str) {
    if read_lock(file).is_some_and(|l| same_person(&l.user, me) && l.host == host()) {
        let _ = std::fs::remove_file(lock_path(file));
    }
}

pub enum Mode {
    Edit,
    /// The plan has another owner.
    Owner(String),
    /// Another person (or another computer) is editing it now.
    Locked(Lock),
}

/// Whether this session can edit the plan. `forced`: "Edit anyway" was chosen against another owner.
pub fn mode(doc: &Value, file: &str, me: &str, forced: bool) -> Mode {
    if let Some(l) = read_lock(file) {
        let mine = same_person(&l.user, me) && l.host == host();
        if !mine && hitos_runtime::now_secs() - l.heartbeat < STALE_SECS {
            return Mode::Locked(l);
        }
    }
    match doc["project"]["owner"].as_str().map(str::trim).filter(|o| !o.is_empty()) {
        Some(o) if !forced && !same_person(o, me) => Mode::Owner(o.to_string()),
        _ => Mode::Edit,
    }
}

pub fn mode_json(m: &Mode) -> Value {
    match m {
        Mode::Edit => json!({"readonly": false}),
        Mode::Owner(o) => json!({"readonly": true, "reason": "owner", "owner": o}),
        Mode::Locked(l) => json!({"readonly": true, "reason": "lock", "user": l.user, "host": l.host, "since": l.since}),
    }
}

/// On closing the console with Ctrl+C, the `.lock` is removed (on Windows; on other systems it expires on its own).
#[cfg(windows)]
pub fn remove_on_exit(file: &str, me: &str) {
    use std::sync::OnceLock;
    static TARGET: OnceLock<(String, String)> = OnceLock::new();
    let _ = TARGET.set((file.to_string(), me.to_string()));
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    unsafe extern "system" fn on_ctrl(_: u32) -> i32 {
        if let Some((f, m)) = TARGET.get() {
            remove_lock(f, m);
        }
        0
    }
    // SAFETY: registers a function without shared mutable state; Windows calls it on its own thread.
    unsafe {
        SetConsoleCtrlHandler(Some(on_ctrl), 1);
    }
}

#[cfg(not(windows))]
pub fn remove_on_exit(_file: &str, _me: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_y_fechas() {
        assert!(same_person("Ana  Pérez", "ana pérez"));
        assert!(!same_person("Ana", "Pedro"));
        assert_eq!(parse_iso("1970-01-02T00:00:01Z"), Some(86401));
    }

    #[test]
    fn el_lock_ajeno_y_reciente_bloquea() {
        let dir = std::env::temp_dir().join(format!("hitos-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("p.hitos").display().to_string();
        let doc = json!({"project": {"owner": "Ana"}});
        assert!(matches!(mode(&doc, &f, "Pedro", false), Mode::Owner(_)));
        assert!(matches!(mode(&doc, &f, "Pedro", true), Mode::Edit));
        assert!(matches!(mode(&doc, &f, "ana", false), Mode::Edit));
        write_lock(&f, "Otra", "2026-11-05T10:00:00Z").unwrap();
        assert!(matches!(mode(&json!({}), &f, "Ana", false), Mode::Locked(_)));
        remove_lock(&f, "Ana");
        assert!(lock_path(&f).exists(), "no se quita el lock de otra persona");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
