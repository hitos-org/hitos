// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Transaction history of a plan: undo, redo and audit.
//! Lives next to the plan, in `.hitos-history/<file name>/`:
//!   log.json            entries {n, at, by, label, ops, hashBefore, hashAfter} and `head`
//!   NNNN-before.hitos   the plan before transaction n (only if it is not the previous one's `after`)
//!   NNNN-after.hitos    the plan after
//!   backups/AAAA-MM-DD.hitos  the plan as it was when changes began that day (the last 30)
//!
//! How much is kept is a per-user setting on this computer (`Retention`): `settings.json` in the
//! config folder (`{"history": {"entries": 200, "backups": 30}}`), overridden by the environment
//! variables `HITOS_HISTORY_ENTRIES` and `HITOS_HISTORY_BACKUPS`. 0 means unlimited.

use crate::i18n::tr;
use crate::{iso, now_secs};
use hitos_core::{input_hash, msg, Lang, Msg};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// How much history is kept. 0 = unlimited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    /// Entries kept; the oldest are deleted.
    pub entries: usize,
    /// Daily copies kept.
    pub backups: usize,
}

impl Default for Retention {
    fn default() -> Self {
        Self { entries: 200, backups: 30 }
    }
}

impl Retention {
    /// This user's setting: `settings.json` in the config folder, then the environment variables.
    pub fn load() -> Self {
        let file = crate::config_dir().and_then(|d| fs::read_to_string(d.join("settings.json")).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let env = |k: &str| std::env::var(k).ok();
        Self::from_sources(file.as_ref(), env("HITOS_HISTORY_ENTRIES").as_deref(), env("HITOS_HISTORY_BACKUPS").as_deref())
    }

    /// Defaults, replaced by `settings` (`{"history": {...}}`) and then by the environment values.
    /// Values that are not whole numbers >= 0 are ignored.
    pub fn from_sources(settings: Option<&Value>, entries_env: Option<&str>, backups_env: Option<&str>) -> Self {
        let mut r = Self::default();
        let h = settings.map(|s| &s["history"]);
        let num = |v: Option<&Value>| v.and_then(Value::as_u64).map(|n| n as usize);
        let env = |v: Option<&str>| v.and_then(|t| t.trim().parse::<usize>().ok());
        if let Some(n) = env(entries_env).or_else(|| num(h.map(|h| &h["entries"]))) {
            r.entries = n;
        }
        if let Some(n) = env(backups_env).or_else(|| num(h.map(|h| &h["backups"]))) {
            r.backups = n;
        }
        r
    }

    fn exceeded(limit: usize, len: usize) -> bool {
        limit > 0 && len > limit
    }
}

pub struct History {
    dir: PathBuf,
    /// Language of errors.
    pub lang: Lang,
    /// How much is kept.
    pub retention: Retention,
}

impl History {
    pub fn open(plan_path: &Path, lang: Lang) -> Result<Self, String> {
        let name = plan_path.file_name().ok_or_else(|| tr(lang, &msg!("rt.history.bad_path")))?.to_string_lossy().into_owned();
        let dir = plan_path.parent().unwrap_or(Path::new(".")).join(".hitos-history").join(name);
        fs::create_dir_all(&dir).map_err(|e| tr(lang, &msg!("rt.io.create_failed", path = dir.display(), error = e)))?;
        Ok(Self { dir, lang, retention: Retention::load() })
    }

    fn text(&self, m: Msg) -> String {
        tr(self.lang, &m)
    }

    fn log(&self) -> Value {
        fs::read_to_string(self.dir.join("log.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"head": 0, "entries": []}))
    }

    fn save_log(&self, v: &Value) -> Result<(), String> {
        let tmp = self.dir.join("log.json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(v).unwrap()).map_err(|e| e.to_string())?;
        fs::rename(&tmp, self.dir.join("log.json")).map_err(|e| e.to_string())
    }

    fn snap(&self, n: u64, which: &str) -> PathBuf {
        self.dir.join(format!("{n:04}-{which}.hitos"))
    }

    fn read_snap(&self, n: u64, which: &str) -> Result<Value, String> {
        // A "before" that was not saved is the "after" of the previous transaction.
        if which == "before" && !self.snap(n, "before").exists() && n > 1 && self.snap(n - 1, "after").exists() {
            return self.read_snap(n - 1, "after");
        }
        let t = fs::read_to_string(self.snap(n, which)).map_err(|e| self.text(msg!("rt.history.missing_copy", n = n, which = which, error = e)))?;
        serde_json::from_str(&t).map_err(|e| e.to_string())
    }

    /// The plan before (`before`) or after (`after`) transaction `n`, to restore or compare it.
    pub fn snapshot(&self, n: u64, which: &str) -> Result<Value, String> {
        if !matches!(which, "before" | "after") {
            return Err(self.text(msg!("rt.history.missing_copy", n = n, which = which, error = "?")));
        }
        self.read_snap(n, which)
    }

    /// Sets (or clears, with an empty name) a name for the version left by transaction `n`.
    pub fn set_name(&self, n: u64, name: &str) -> Result<(), String> {
        let mut log = self.log();
        let e = log["entries"].as_array_mut().and_then(|a| a.iter_mut().find(|e| e["n"] == n)).ok_or_else(|| self.text(msg!("rt.history.nothing_undo")))?;
        if name.trim().is_empty() {
            e.as_object_mut().map(|o| o.shift_remove("name"));
        } else {
            e["name"] = json!(name.trim());
        }
        self.save_log(&log)
    }

    /// Copy of the plan when changes begin each day; the latest are kept.
    fn daily_backup(&self, before: &Value) {
        let dir = self.dir.join("backups");
        let day = iso(now_secs())[..10].to_string();
        let p = dir.join(format!("{day}.hitos"));
        if p.exists() || fs::create_dir_all(&dir).is_err() || fs::write(&p, before.to_string()).is_err() {
            return;
        }
        let mut all: Vec<PathBuf> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "hitos")).collect();
        all.sort();
        while Retention::exceeded(self.retention.backups, all.len()) {
            let _ = fs::remove_file(all.remove(0));
        }
    }

    /// Daily copies, newest to oldest: (day, path).
    pub fn backups(&self) -> Vec<(String, PathBuf)> {
        let mut v: Vec<(String, PathBuf)> = fs::read_dir(self.dir.join("backups"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some((e.path().file_stem()?.to_string_lossy().into_owned(), e.path())))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v
    }

    /// Records an already applied transaction. Discards what could be redone.
    pub fn record(&self, before: &Value, after: &Value, ops: &[Value], by: &str, label: &str) -> Result<u64, String> {
        let mut log = self.log();
        let head = log["head"].as_u64().unwrap_or(0);
        let mut entries: Vec<Value> = log["entries"].as_array().cloned().unwrap_or_default();
        for e in entries.iter().filter(|e| e["n"].as_u64().unwrap_or(0) > head) {
            let n = e["n"].as_u64().unwrap_or(0);
            let _ = fs::remove_file(self.snap(n, "before"));
            let _ = fs::remove_file(self.snap(n, "after"));
        }
        entries.retain(|e| e["n"].as_u64().unwrap_or(0) <= head);
        let n = head + 1;
        self.daily_backup(before);
        // The "before" is almost always the previous "after": then it is not saved twice.
        let same = entries.last().is_some_and(|e| e["n"] == head && e["hashAfter"].as_str() == Some(&input_hash(before)));
        if !same {
            fs::write(self.snap(n, "before"), before.to_string()).map_err(|e| e.to_string())?;
        }
        fs::write(self.snap(n, "after"), after.to_string()).map_err(|e| e.to_string())?;
        entries.push(json!({"n": n, "at": iso(now_secs()), "by": by, "label": label, "ops": ops,
            "hashBefore": input_hash(before), "hashAfter": input_hash(after)}));
        while Retention::exceeded(self.retention.entries, entries.len()) {
            let old = entries.remove(0);
            let k = old["n"].as_u64().unwrap_or(0);
            let _ = fs::remove_file(self.snap(k, "before"));
            // If the next one used this "after" as its "before", it becomes its own.
            if !self.snap(k + 1, "before").exists() {
                let _ = fs::rename(self.snap(k, "after"), self.snap(k + 1, "before"));
            }
            let _ = fs::remove_file(self.snap(k, "after"));
        }
        log["head"] = json!(n);
        log["entries"] = json!(entries);
        self.save_log(&log)?;
        Ok(n)
    }

    /// Plan before the last transaction. `current` is the plan as it is on disk:
    /// if someone changed it outside Hitos, it is not undone without `force`.
    pub fn undo(&self, current: &Value, force: bool) -> Result<(Value, String), String> {
        let mut log = self.log();
        let head = log["head"].as_u64().unwrap_or(0);
        let e = log["entries"].as_array().and_then(|a| a.iter().find(|e| e["n"] == head)).cloned().ok_or_else(|| self.text(msg!("rt.history.nothing_undo")))?;
        if !force && e["hashAfter"].as_str() != Some(&input_hash(current)) {
            return Err(self.text(msg!("rt.history.changed_undo")));
        }
        let doc = self.read_snap(head, "before")?;
        log["head"] = json!(head - 1);
        self.save_log(&log)?;
        Ok((doc, e["label"].as_str().unwrap_or("").to_string()))
    }

    pub fn redo(&self, current: &Value, force: bool) -> Result<(Value, String), String> {
        let mut log = self.log();
        let head = log["head"].as_u64().unwrap_or(0);
        let e = log["entries"].as_array().and_then(|a| a.iter().find(|e| e["n"] == head + 1)).cloned().ok_or_else(|| self.text(msg!("rt.history.nothing_redo")))?;
        if !force && e["hashBefore"].as_str() != Some(&input_hash(current)) {
            return Err(self.text(msg!("rt.history.changed_redo")));
        }
        let doc = self.read_snap(head + 1, "after")?;
        log["head"] = json!(head + 1);
        self.save_log(&log)?;
        Ok((doc, e["label"].as_str().unwrap_or("").to_string()))
    }

    /// Whether there is something to undo and something to redo.
    pub fn state(&self) -> (bool, bool) {
        let log = self.log();
        let head = log["head"].as_u64().unwrap_or(0);
        let has = |n: u64| log["entries"].as_array().is_some_and(|a| a.iter().any(|e| e["n"] == n));
        (head > 0 && has(head), has(head + 1))
    }

    /// Entries, newest to oldest, with `applied` = whether they are in effect.
    pub fn list(&self) -> Vec<Value> {
        let log = self.log();
        let head = log["head"].as_u64().unwrap_or(0);
        let mut v: Vec<Value> = log["entries"].as_array().cloned().unwrap_or_default();
        for e in v.iter_mut() {
            e["applied"] = json!(e["n"].as_u64().unwrap_or(0) <= head);
            e.as_object_mut().unwrap().shift_remove("ops");
        }
        v.reverse();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deshacer_y_rehacer() {
        let dir = std::env::temp_dir().join(format!("hitos-hist-{}-{}", std::process::id(), now_secs()));
        fs::create_dir_all(&dir).unwrap();
        let plan = dir.join("p.hitos");
        let mut h = History::open(&plan, Lang::En).unwrap();
        let (a, b, c) = (json!({"v": 1}), json!({"v": 2}), json!({"v": 3}));
        h.record(&a, &b, &[], "yo", "uno").unwrap();
        h.record(&b, &c, &[], "yo", "dos").unwrap();
        // The second's "before" is the first's "after": not saved twice.
        assert!(!h.snap(2, "before").exists());
        assert_eq!(h.snapshot(2, "before").unwrap(), b);
        assert_eq!(h.backups().len(), 1);
        h.set_name(1, "Enviado al cliente").unwrap();
        assert_eq!(h.list()[1]["name"], "Enviado al cliente");
        assert_eq!(h.state(), (true, false));
        assert_eq!(h.undo(&c, false).unwrap().0, b);
        assert!(h.undo(&json!({"v": 9}), false).is_err());
        assert_eq!(h.undo(&b, false).unwrap().0, a);
        assert_eq!(h.undo(&a, false).unwrap_err(), "Nothing to undo");
        h.lang = Lang::De;
        assert_eq!(h.undo(&a, false).unwrap_err(), "Nichts rückgängig zu machen");
        h.lang = Lang::Es;
        assert_eq!(h.undo(&a, false).unwrap_err(), "No hay nada que deshacer");
        assert_eq!(h.redo(&a, false).unwrap().0, b);
        // A new transaction discards what could be redone.
        h.record(&b, &json!({"v": 4}), &[], "yo", "tres").unwrap();
        assert!(h.redo(&json!({"v": 4}), false).is_err());
        assert_eq!(h.list().len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn retencion_configurable() {
        assert_eq!(Retention::from_sources(None, None, None), Retention { entries: 200, backups: 30 });
        let file = json!({"history": {"entries": 5, "backups": 0}});
        assert_eq!(Retention::from_sources(Some(&file), None, None), Retention { entries: 5, backups: 0 });
        // The environment wins over the file; invalid values are ignored.
        assert_eq!(Retention::from_sources(Some(&file), Some(" 0 "), Some("x")), Retention { entries: 0, backups: 0 });
        assert_eq!(Retention::from_sources(Some(&json!({"history": {"entries": -1}})), None, Some("7")), Retention { entries: 200, backups: 7 });
        assert!(!Retention::exceeded(0, 1_000_000));
        assert!(Retention::exceeded(3, 4) && !Retention::exceeded(3, 3));

        let dir = std::env::temp_dir().join(format!("hitos-hist-ret-{}-{}", std::process::id(), now_secs()));
        fs::create_dir_all(&dir).unwrap();
        let plan = dir.join("p.hitos");
        let mut h = History::open(&plan, Lang::En).unwrap();
        h.retention = Retention { entries: 2, backups: 1 };
        for i in 0..4 {
            h.record(&json!({"v": i}), &json!({"v": i + 1}), &[], "yo", "x").unwrap();
        }
        let ns: Vec<u64> = h.list().iter().map(|e| e["n"].as_u64().unwrap()).collect();
        assert_eq!(ns, vec![4, 3]);
        // The oldest kept entry can still be undone to its "before".
        assert_eq!(h.snapshot(3, "before").unwrap(), json!({"v": 2}));
        // Unlimited: nothing more is deleted.
        h.retention = Retention { entries: 0, backups: 0 };
        for i in 4..8 {
            h.record(&json!({"v": i}), &json!({"v": i + 1}), &[], "yo", "x").unwrap();
        }
        assert_eq!(h.list().len(), 6);
        let _ = fs::remove_dir_all(&dir);
    }
}
