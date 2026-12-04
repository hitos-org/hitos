// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Several projects: inserting one project into another, and programs.

use crate::lang::{lang, tr};
use crate::{diag_json, fail, failm, load, opt, print_diags};
use hitos_core::edit::duration_text;
use hitos_core::program::{combine, insert, START_MARK};
use hitos_core::{schedule_document, Diagnostic, Options};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "program" => program(args),
        "insert" => insert_cmd(args),
        _ => return false,
    }
    true
}

fn usage() -> ! {
    fail(2, &tx!("cli.usage.multi"))
}

fn positional(args: &[String], n: usize) -> Option<&String> {
    args.get(n).filter(|a| !a.starts_with('-'))
}

fn stem(path: &str) -> String {
    Path::new(path).file_stem().map_or_else(|| tx!("cli.word.project_file"), |s| s.to_string_lossy().into_owned())
}

fn save(path: &str, doc: &Value) {
    crate::write_atomic(path, serde_json::to_string_pretty(doc).unwrap() + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = path, error = e)));
}

fn load_program(path: &str) -> Value {
    let doc = load(path);
    if !doc["subprojects"].is_array() {
        fail(1, &tx!("cli.multi.not_program", path = path));
    }
    doc
}

/// Subproject files are read relative to the program's folder.
pub(crate) fn source_path(program: &str, source: &str) -> PathBuf {
    Path::new(program).parent().unwrap_or(Path::new("")).join(source)
}

fn read_sub(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| tx!("cli.err.invalid_json", error = e))
}

/// Reads the subprojects; one that cannot be read arrives as `None` and the core decides.
fn read_subs(program: &str, doc: &Value) -> Vec<(String, Option<Value>)> {
    let mut out = vec![];
    for e in doc["subprojects"].as_array().into_iter().flatten() {
        let id = e["id"].as_str().unwrap_or("").to_string();
        let sub = match e["source"].as_str() {
            Some(src) => {
                let p = source_path(program, src);
                read_sub(&p).map_err(|err| eprintln!("{}", tx!("cli.multi.cannot_read_sub", path = p.display(), error = err))).ok()
            }
            None => None,
        };
        out.push((id, sub));
    }
    out
}

fn combined(program: &str, doc: &Value) -> (Value, Vec<Diagnostic>) {
    combine(doc, &read_subs(program, doc), lang()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.multi.cannot_combine"))
    })
}

fn program(args: &[String]) {
    let (Some(sub), Some(file)) = (positional(args, 1), positional(args, 2)) else { usage() };
    match sub.as_str() {
        "new" => {
            if Path::new(file).exists() {
                fail(2, &tx!("cli.edit.exists", file = file));
            }
            let (Some(name), Some(start)) = (opt(args, "--nombre"), opt(args, "--inicio")) else { usage() };
            if hitos_core::calendar::parse_instant(start).is_none() {
                fail(2, &tx!("cli.multi.invalid_start", date = start));
            }
            let id = opt(args, "--id").cloned().unwrap_or_else(|| stem(file));
            save(file, &json!({"hitos": "0.1", "project": {"id": id, "name": name, "start": start}, "subprojects": [], "links": []}));
            println!("{}", tx!("cli.multi.created", file = file));
        }
        "add" => {
            let Some(path) = positional(args, 3) else { usage() };
            let mut doc = load_program(file);
            let id = opt(args, "--id").cloned().unwrap_or_else(|| stem(path));
            if id.is_empty() || id.contains([':', '/', '~']) {
                fail(2, &tx!("cli.multi.invalid_sub_id", id = format!("{id:?}")));
            }
            if doc["subprojects"].as_array().unwrap().iter().any(|s| s["id"] == id.as_str()) {
                fail(1, &tx!("cli.multi.sub_exists", id = id));
            }
            let sub = load(path);
            if sub.get("subprojects").is_some() {
                fail(1, &tx!("cli.multi.sub_is_program", path = path));
            }
            let source = relative_source(file, path);
            doc["subprojects"].as_array_mut().unwrap().push(json!({"id": id, "source": source}));
            save(file, &doc);
            println!("{}", tx!("cli.multi.sub_added", id = id, source = source));
        }
        "link" => {
            let (Some(from), Some(to)) = (positional(args, 3), positional(args, 4)) else { usage() };
            let mut doc = load_program(file);
            for r in [from, to] {
                let Some((s, id)) = r.split_once(':') else { fail(2, &tx!("cli.multi.expected_ref", text = r)) };
                let Some(e) = doc["subprojects"].as_array().unwrap().iter().find(|x| x["id"] == s) else {
                    fail(1, &tx!("cli.multi.no_sub", id = s))
                };
                // If the file can be read, the item must exist; if not, it is checked when combining.
                if let Some(sub) = e["source"].as_str().and_then(|src| read_sub(&source_path(file, src)).ok()) {
                    if !sub["items"].as_array().into_iter().flatten().any(|x| x["id"] == id) {
                        fail(1, &tx!("cli.multi.sub_no_item", sub = s, id = id));
                    }
                }
            }
            let kind = opt(args, "--tipo").map_or("FS".to_string(), |t| t.to_uppercase());
            if !["FS", "SS", "FF", "SF"].contains(&kind.as_str()) {
                fail(2, &tx!("cli.multi.invalid_link_type", kind = kind));
            }
            if !doc["links"].is_array() {
                doc["links"] = json!([]);
            }
            let list = doc["links"].as_array_mut().unwrap();
            if list.iter().any(|l| l["from"] == from.as_str() && l["to"] == to.as_str()) {
                fail(1, &tx!("cli.multi.link_exists", from = from, to = to));
            }
            let mut l = json!({"from": from, "to": to, "type": kind});
            if let Some(lag) = opt(args, "--desfase") {
                l["lag"] = json!(duration_text(lag).unwrap_or_else(|e| failm(2, &e)));
            }
            list.push(l);
            save(file, &doc);
            println!("{}", tx!("cli.multi.link_added", from = from, to = to, kind = kind));
        }
        "schedule" => schedule(file, args),
        "export-html" => {
            let Some(target) = opt(args, "-o") else { usage() };
            let doc = load_program(file);
            let (combo, d) = combined(file, &doc);
            print_diags(&d);
            let html = crate::export_html(&combo, args);
            crate::write_atomic(target, html).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = target, error = e)));
            println!("{}", tx!("cli.multi.html_written", path = target));
        }
        _ => usage(),
    }
}

/// Subproject path relative to the program's folder, if inside it; otherwise absolute.
fn relative_source(program: &str, path: &str) -> String {
    let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let dir = abs(Path::new(program)).parent().map(Path::to_path_buf).unwrap_or_default();
    let full = abs(Path::new(path));
    match full.strip_prefix(&dir) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => full.to_string_lossy().into_owned(),
    }
}

fn schedule(file: &str, args: &[String]) {
    let as_json = args.iter().any(|a| a == "--json");
    let mut doc = load_program(file);
    let (combo, mut diags) = combined(file, &doc);
    let (out, more) = schedule_document(&combo, Options::default()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.multi.cannot_schedule"))
    });
    // Tasks without predecessor or successor are normal across projects: not repeated here.
    diags.extend(more.into_iter().filter(|d| !d.code.starts_with("HIT-Q02")));
    let target = opt(args, "-o").cloned().unwrap_or_else(|| {
        source_path(file, &format!("{}.{}.hitos", stem(file), tx!("cli.multi.combined_suffix"))).to_string_lossy().into_owned()
    });
    save(&target, &out);

    let c = &out["computed"];
    let mut subs = vec![];
    let mut changed = false;
    for e in doc["subprojects"].as_array_mut().unwrap() {
        let id = e["id"].as_str().unwrap_or("").to_string();
        let item = out["items"].as_array().unwrap().iter().find(|x| x["id"] == id.as_str()).cloned().unwrap_or(json!({}));
        let stale = item["stale"] == true;
        let (start, finish) = (c["items"][&id]["start"].clone(), c["items"][&id]["finish"].clone());
        let name = item["name"].as_str().unwrap_or(&id).to_string();
        if !stale {
            let known = json!({"name": name, "start": start, "finish": finish});
            if e["lastKnown"] != known {
                e["lastKnown"] = known;
                changed = true;
            }
        }
        subs.push(json!({"id": id, "name": name, "start": start, "finish": finish, "stale": stale}));
    }
    if changed {
        save(file, &doc);
    }
    let critical: Vec<&str> = c["criticalPath"].as_array().into_iter().flatten()
        .filter_map(Value::as_str)
        .filter(|id| !id.ends_with(START_MARK))
        .collect();
    if as_json {
        println!("{}", serde_json::to_string_pretty(&json!({"finish": c["finish"], "criticalPath": critical, "subprojects": subs,
            "diagnostics": diags.iter().map(|d| diag_json(d, lang())).collect::<Vec<_>>(), "output": target})).unwrap());
        return;
    }
    print_diags(&diags);
    println!("{}", tx!("cli.multi.finish", finish = c["finish"].as_str().unwrap_or("?")));
    for s in &subs {
        println!("  {:<10} {} → {}  {}", s["id"].as_str().unwrap(), s["start"].as_str().unwrap_or("?"), s["finish"].as_str().unwrap_or("?"), s["name"].as_str().unwrap());
    }
    println!("{}", tx!("cli.main.critical_path", path = critical.join(" → ")));
    if let Some(r) = c["resources"].as_object() {
        for (id, x) in r.iter().filter(|(_, x)| x["overallocatedDays"].as_i64().unwrap_or(0) > 0) {
            println!("{}", tx!("cli.multi.overallocated", id = id, n = x["overallocatedDays"].clone(), date = x["firstOverallocation"].as_str().unwrap_or("?"), peak = x["peakPercent"].clone()));
        }
    }
    println!("{}", tx!("cli.multi.combined", path = target));
}

fn insert_cmd(args: &[String]) {
    let (Some(file), Some(other_path)) = (positional(args, 1), positional(args, 2)) else { usage() };
    let target = load(file);
    let other = load(other_path);
    // Without --prefijo, the other project's short id; if it has none, its file name.
    let prefix = opt(args, "--prefijo").cloned().or_else(|| {
        other["project"]["id"].as_str().filter(|s| !s.is_empty()).is_none().then(|| format!("{}.", stem(other_path)))
    });
    let (ops, report) = insert(&target, &other, opt(args, "--bajo").map(String::as_str), prefix.as_deref()).unwrap_or_else(|e| failm(1, &e));
    crate::cmd_edit::commit(file, &target, ops, &tx!("cli.label.inserted", name = stem(other_path)), args);
    for r in &report {
        println!("  {}", tr(r));
    }
}
