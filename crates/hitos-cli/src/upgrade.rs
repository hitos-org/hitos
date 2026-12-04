// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.

//! Moving this computer's settings from one version of Hitos to the next. `version.json` in the user's
//! config folder records the last version that ran here; when a newer one starts (or the installer runs
//! `hitos upgrade`), the steps of the versions in between run once, in order.
//!
//! Plans need no step here: they are upgraded when they are opened (the engine recalculates a cache written
//! by another version, and a newer format is reported with HIT-Q001 / HIT-E002).

use crate::lang::tr;
use hitos_core::msg;
use serde_json::{json, Value};
use std::path::Path;

/// A step of an upgrade: the version that introduces it and what it does with the config folder. Steps
/// must be safe to run again (an interrupted upgrade repeats them).
type Step = (&'static str, fn(&Path) -> Result<(), String>);

/// None yet: 0.1.1 changed only how plans are calculated, and plans upgrade themselves on open.
const STEPS: &[Step] = &[];

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `"a.b.c"` as numbers (missing parts are 0; anything else, `None`).
pub fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next().unwrap_or(Some(0))?, it.next().unwrap_or(Some(0))?))
}

/// What happened when this version started.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// First run on this computer, or the same version as last time.
    Current,
    /// Updated from an earlier version; the steps in between ran.
    Upgraded { from: String, steps: usize },
    /// An earlier version than the one that last ran here: settings a newer version wrote may be ignored.
    Older { last: String },
}

/// Runs the pending steps in `dir` and records this version. Without a config folder, nothing to do.
pub fn run_in(dir: &Path, current: &str, steps: &[Step]) -> Result<Outcome, String> {
    let file = dir.join("version.json");
    let last = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let last = last.as_ref().and_then(|v| v["version"].as_str()).map(String::from);
    let (Some(cur), lv) = (parse(current), last.as_deref().and_then(parse)) else { return Ok(Outcome::Current) };
    let outcome = match (last, lv) {
        (Some(l), Some(lv)) if lv > cur => return Ok(Outcome::Older { last: l }),
        (Some(l), Some(lv)) if lv < cur => {
            let todo: Vec<&Step> = steps.iter().filter(|(v, _)| parse(v).is_some_and(|v| v > lv && v <= cur)).collect();
            for (_, step) in &todo {
                step(dir)?;
            }
            Outcome::Upgraded { from: l, steps: todo.len() }
        }
        _ => Outcome::Current,
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::write_atomic(&file, serde_json::to_string_pretty(&json!({"version": current})).unwrap() + "\n").map_err(|e| e.to_string())?;
    Ok(outcome)
}

/// On start: upgrades quietly; only a problem or an older version is said.
pub fn check() -> Option<Outcome> {
    let dir = hitos_runtime::config_dir()?;
    match run_in(&dir, VERSION, STEPS) {
        Ok(o) => {
            if let Outcome::Older { last } = &o {
                eprintln!("{}", tr(&msg!("cli.upgrade.older", last = last, current = VERSION)));
            }
            Some(o)
        }
        Err(e) => {
            eprintln!("{}", tr(&msg!("cli.upgrade.failed", error = e)));
            None
        }
    }
}

/// `hitos upgrade`: what the installer runs after copying the files.
pub fn command() {
    match check() {
        Some(Outcome::Upgraded { from, .. }) => println!("{}", tr(&msg!("cli.upgrade.done", from = from, current = VERSION))),
        Some(Outcome::Current) => println!("{}", tr(&msg!("cli.upgrade.current", current = VERSION))),
        Some(Outcome::Older { .. }) => {}
        None => std::process::exit(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("hitos-upgrade-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn versiones() {
        assert_eq!(parse("0.1.1"), Some((0, 1, 1)));
        assert_eq!(parse("v0.2"), Some((0, 2, 0)));
        assert!(parse("0.1.1") > parse("0.1.0") && parse("0.10.0") > parse("0.9.9"));
        assert_eq!(parse("x"), None);
    }

    #[test]
    fn pasos_entre_versiones_una_sola_vez() {
        let d = tmp("pasos");
        fn mark(dir: &Path) -> Result<(), String> {
            let f = dir.join("marks.txt");
            let n = std::fs::read_to_string(&f).unwrap_or_default();
            std::fs::write(f, n + "x").map_err(|e| e.to_string())
        }
        let steps: &[Step] = &[("0.1.1", mark), ("0.2.0", mark), ("0.3.0", mark)];
        // First run: nothing to upgrade, the version is recorded.
        assert_eq!(run_in(&d, "0.1.0", steps), Ok(Outcome::Current));
        // 0.1.0 → 0.2.0: the steps of 0.1.1 and 0.2.0, not that of 0.3.0.
        assert_eq!(run_in(&d, "0.2.0", steps), Ok(Outcome::Upgraded { from: "0.1.0".into(), steps: 2 }));
        assert_eq!(std::fs::read_to_string(d.join("marks.txt")).unwrap(), "xx");
        // Again the same version: nothing.
        assert_eq!(run_in(&d, "0.2.0", steps), Ok(Outcome::Current));
        // An older version starts afterwards: it says so and records nothing.
        assert_eq!(run_in(&d, "0.1.1", steps), Ok(Outcome::Older { last: "0.2.0".into() }));
        assert_eq!(run_in(&d, "0.3.0", steps), Ok(Outcome::Upgraded { from: "0.2.0".into(), steps: 1 }));
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Asks hitos.org for the latest version (only when the user asks): what the settings panels show.
pub fn latest_json(l: hitos_core::Lang) -> Value {
    match hitos_runtime::update::check(VERSION) {
        Ok(mut v) => {
            v["ok"] = json!(true);
            v
        }
        Err(m) => json!({"ok": false, "installed": VERSION, "error": crate::lang::tr_in(l, &m)}),
    }
}

/// `hitos check-updates`.
pub fn check_command() {
    let v = latest_json(crate::lang::lang());
    if v["ok"] != true {
        crate::fail(4, v["error"].as_str().unwrap_or(""));
    }
    let latest = v["latest"].as_str().unwrap_or("");
    if v["newer"] == true {
        println!("{}", tr(&msg!("cli.upd.newer", latest = latest, installed = VERSION, url = v["download"].as_str().unwrap_or(""))));
    } else {
        println!("{}", tr(&msg!("cli.upd.latest", version = VERSION)));
    }
}
