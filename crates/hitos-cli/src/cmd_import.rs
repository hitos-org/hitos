// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Import and export: .mpp, Excel, CSV, resources with matching, MSPDI.

use crate::lang::{lang, tr};
use crate::{fail, failm, load, opt, print_diags, print_report};
use hitos_core::matching::{self, Decision, Suggestion};
use hitos_core::mspdi::{import_mspdi, Report};
use hitos_core::{schedule_document, table, Options};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Formats MPXJ reads and Hitos does not read directly.
const MPXJ: [&str; 6] = ["mpp", "mpt", "mpx", "xer", "pmxml", "pp"];
const TABLES: [&str; 6] = ["csv", "xlsx", "xlsm", "xlsb", "xls", "ods"];

fn ext(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "convert" => {
            let Some(file) = args.get(1) else { return false };
            let target = opt(args, "-o").map(String::as_str).unwrap_or("");
            let (src, dst) = (ext(file), ext(target));
            if MPXJ.contains(&src.as_str()) {
                convert_mpxj(file, args);
            } else if TABLES.contains(&src.as_str()) {
                convert_table(file, args);
            } else if dst == "xml" && src != "xml" {
                export(file, args);
            } else if src == "xml" && opt(args, "--pool").is_some() {
                let xml = std::fs::read_to_string(file).unwrap_or_else(|e| fail(3, &tx!("cli.err.read", path = file, error = e)));
                imported(import_mspdi(&xml, lang()).unwrap_or_else(|e| failm(1, &e)), args);
            } else {
                return false;
            }
        }
        "progress-import" => progress_import(args),
        "pool" => pool(args),
        "resources" if args.get(1).map(String::as_str) == Some("match") => {
            let Some(file) = args.get(2).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
            let Some(pool) = opt(args, "--pool") else { fail(2, &tx!("cli.imp.missing_pool")) };
            run_match(file, pool, args);
        }
        _ => return false,
    }
    true
}

/// Help for the import commands, in the CLI language.
fn usage() -> String {
    tx!("cli.usage.import")
}

fn target(args: &[String]) -> &str {
    opt(args, "-o").map(String::as_str).unwrap_or_else(|| fail(2, &tx!("cli.imp.missing_output")))
}

fn write_json(path: &str, v: &Value) {
    crate::write_atomic(path, serde_json::to_string_pretty(v).unwrap() + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = path, error = e)));
}

/// Saves the import, reports and, with `--pool`, matches the resources against the pool.
fn imported((doc, report): (Value, Report), args: &[String]) {
    let out = target(args);
    write_json(out, &doc);
    print_report(out, &report, args.iter().any(|a| a == "--json"), &tx!("cli.report.converted"));
    if let Some(p) = opt(args, "--pool") {
        run_match(out, p, args);
    }
}

// ---------- .mpp via MPXJ ----------

/// The script next to the executable, in the repository (target/release → root) or in scripts/ of the current directory.
fn find_script() -> Option<PathBuf> {
    let mut places = vec![];
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        places.push(dir.join("mpp2xml.py"));
        places.push(dir.join("scripts").join("mpp2xml.py"));
        places.push(dir.join("..").join("..").join("scripts").join("mpp2xml.py"));
    }
    places.push(PathBuf::from("scripts").join("mpp2xml.py"));
    places.into_iter().find(|p| p.is_file())
}

fn temp_path(ext: &str) -> PathBuf {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("hitos-{}-{n}.{ext}", std::process::id()))
}

fn convert_mpxj(file: &str, args: &[String]) {
    target(args);
    let script = find_script().unwrap_or_else(|| fail(3, &tx!("cli.imp.no_script")));
    let tmp = temp_path("xml");
    let candidates: Vec<String> = match std::env::var("HITOS_PYTHON") {
        Ok(p) if !p.is_empty() => vec![p],
        _ => vec!["python".into(), "python3".into(), "py".into()],
    };
    let mut result = None;
    for py in &candidates {
        match std::process::Command::new(py).arg(&script).arg(file).arg(&tmp).env("HITOS_LANG", lang().code()).output() {
            Ok(o) => {
                result = Some(o);
                break;
            }
            Err(_) => continue,
        }
    }
    let Some(o) = result else {
        fail(3, &tx!("cli.imp.no_python"))
    };
    let err = String::from_utf8_lossy(&o.stderr);
    // Java and log4j write warnings that mean nothing to whoever converts.
    let err: Vec<&str> = err.lines().filter(|l| !l.starts_with("WARNING:") && !l.contains("Log4j") && !l.trim().is_empty()).collect();
    if !o.status.success() {
        let _ = std::fs::remove_file(&tmp);
        if o.status.code() == Some(3) || err.iter().any(|l| l.contains("No module named")) {
            fail(3, &format!("{}{}", tx!("cli.imp.install_mpxj"), err.iter().find(|l| l.contains("Java:")).map_or(String::new(), |l| format!("\n{l}"))));
        }
        fail(3, &tx!("cli.imp.mpxj_failed", file = file, error = err.join("\n")));
    }
    let xml = std::fs::read_to_string(&tmp).unwrap_or_else(|e| fail(3, &tx!("cli.imp.mpxj_no_xml", error = e)));
    let _ = std::fs::remove_file(&tmp);
    imported(import_mspdi(&xml, lang()).unwrap_or_else(|e| failm(1, &e)), args);
}

// ---------- Excel and CSV ----------

fn read_table(path: &str, sheet: Option<&String>) -> Vec<Vec<String>> {
    table_rows(path, sheet.map(String::as_str)).unwrap_or_else(|(code, m)| fail(code, &m))
}

/// Rows of a CSV or an Excel sheet (the first, or the given one). The error carries the exit code.
pub(crate) fn table_rows(path: &str, sheet: Option<&str>) -> Result<Vec<Vec<String>>, (i32, String)> {
    if ext(path) == "csv" {
        let b = std::fs::read(path).map_err(|e| (3, tx!("cli.err.read", path = path, error = e)))?;
        return Ok(table::parse_csv(&table::decode_text(&b)));
    }
    use calamine::{open_workbook_auto, Data, Reader};
    let mut wb = open_workbook_auto(path).map_err(|e| (3, tx!("cli.imp.cannot_open", path = path, error = e)))?;
    let names = wb.sheet_names();
    let name = match sheet {
        Some(s) => names.iter().find(|n| n.eq_ignore_ascii_case(s)).cloned().ok_or_else(|| (2, tx!("cli.imp.no_sheet", sheet = s, sheets = names.join(", "))))?,
        None => names.first().cloned().ok_or_else(|| (1, tx!("cli.imp.no_sheets")))?,
    };
    let range = wb.worksheet_range(&name).map_err(|e| (3, tx!("cli.imp.cannot_read_sheet", sheet = name, error = e)))?;
    Ok(range
        .rows()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
                    Data::Int(i) => i.to_string(),
                    Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => (*f as i64).to_string(),
                    Data::Float(f) => f.to_string(),
                    Data::Bool(b) => if *b { "sí".into() } else { "no".into() },
                    // A cell with duration format ([h]:mm) is a fraction of a day.
                    Data::DateTime(d) if d.is_duration() => format!("{}h", (d.as_f64() * 24.0 * 100.0).round() / 100.0),
                    Data::DateTime(d) => table::excel_date(d.as_f64()),
                    Data::Error(_) | Data::Empty => String::new(),
                })
                .collect()
        })
        .collect())
}

pub(crate) fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (y, m, d) = hitos_core::calendar::civil_from_days(secs.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Project identifier shaped like a UUID v4, from the clock and the process.
pub(crate) fn new_id() -> String {
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64) ^ ((std::process::id() as u64) << 32);
    let mut next = || {
        x = x.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    };
    let (a, b) = (next(), next());
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, (b >> 48) & 0x3fff | 0x8000, b & 0xffff_ffff_ffff)
}

fn convert_table(file: &str, args: &[String]) {
    let out = target(args).to_string();
    let rows = read_table(file, opt(args, "--hoja"));
    let stem = Path::new(file).file_stem().map_or_else(|| tx!("cli.word.project_name"), |s| s.to_string_lossy().into_owned());
    let id = new_id();
    let today = today();
    let o = table::TableOptions {
        id: &id,
        name: opt(args, "--nombre").map_or(stem.as_str(), String::as_str),
        start: opt(args, "--inicio").map(String::as_str),
        today: &today,
        calendar: opt(args, "--calendario").map_or("lun-vie-8-17", String::as_str),
        lang: lang(),
    };
    let (doc, report) = table::import_table(&rows, &o).unwrap_or_else(|e| failm(1, &e));
    match schedule_document(&doc, Options::default()) {
        Ok((computed, _)) => {
            write_json(&out, &computed);
            print_report(&out, &report, args.iter().any(|a| a == "--json"), &tx!("cli.report.converted"));
            if !args.iter().any(|a| a == "--json") {
                println!("{}", tx!("cli.main.plan_finish", finish = computed["computed"]["finish"].as_str().unwrap_or("")));
            }
        }
        Err(d) => {
            // Saved anyway so it can be fixed; the report says what fails.
            write_json(&out, &doc);
            print_report(&out, &report, args.iter().any(|a| a == "--json"), &tx!("cli.report.converted"));
            print_diags(&d);
            eprintln!("{}", tx!("cli.imp.imported_has_errors", file = &out));
        }
    }
    if let Some(p) = opt(args, "--pool") {
        run_match(&out, p, args);
    }
}

fn progress_import(args: &[String]) {
    let (Some(file), Some(src)) = (args.get(1).filter(|a| !a.starts_with('-')), args.get(2).filter(|a| !a.starts_with('-'))) else { fail(2, &usage()) };
    let doc = load(file);
    let rows = read_table(src, opt(args, "--hoja"));
    let (plan, d) = hitos_core::parse_plan(&hitos_core::reference::calculable(&doc));
    let Some(plan) = plan else {
        print_diags(&d);
        fail(1, &tx!("cli.edit.plan_has_errors"))
    };
    let s = hitos_core::schedule(plan, Options::default()).unwrap_or_else(|e| {
        print_diags(&e);
        fail(1, &tx!("cli.imp.cannot_schedule"))
    });
    let (ops, report) = table::progress_ops(&doc, &s, &rows, lang()).unwrap_or_else(|e| failm(1, &e));
    crate::print_notes(&report, 10, true);
    if ops.is_empty() {
        fail(1, &tx!("cli.imp.no_progress"));
    }
    let label = tx!("cli.label.progress_imported", file = Path::new(src).file_name().map_or(src.clone(), |n| n.to_string_lossy().into_owned()), n = report.translated.get("tasks").unwrap_or(&0));
    crate::cmd_edit::commit(file, &doc, ops, &label, args);
}

// ---------- MSPDI ----------

fn export(file: &str, args: &[String]) {
    let out = target(args);
    let doc = load(file);
    let (xml, report) = hitos_core::mspdi_export::export_mspdi(&doc, lang()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.imp.not_exported"))
    });
    std::fs::write(out, xml).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = out, error = e)));
    print_report(out, &report, args.iter().any(|a| a == "--json"), &tx!("cli.imp.exported"));
}

// ---------- Shared pool and matching ----------

fn pool(args: &[String]) {
    let (Some(sub), Some(file)) = (args.get(1), args.get(2)) else { fail(2, &usage()) };
    match sub.as_str() {
        "new" => {
            if Path::new(file).exists() {
                fail(2, &tx!("cli.edit.exists", file = file));
            }
            write_json(file, &matching::new_pool());
            println!("{}", tx!("cli.imp.pool_created", file = file));
        }
        "list" => {
            let p = load_pool(file);
            let list = matching::pool_resources(&p);
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
                return;
            }
            println!("{}", tx!("cli.imp.pool_count", n = list.len(), file = file));
            for r in &list {
                let s = |k: &str| r[k].as_str().unwrap_or("");
                let aliases: Vec<&str> = r["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                println!("{:<24} {:<28} {:<8} {:<8} {}{}", s("id"), s("name"), crate::cmd_edit::resource_type_text(r["type"].as_str().unwrap_or("work")),
                    crate::cmd_edit::resource_kind_text(&r["kind"]), s("email"),
                    if aliases.is_empty() { String::new() } else { format!("  {}", tx!("cli.imp.aliases", list = aliases.join(", "))) });
            }
        }
        _ => fail(2, &usage()),
    }
}

fn load_pool(path: &str) -> Value {
    if !Path::new(path).exists() {
        fail(2, &tx!("cli.imp.no_pool", path = path));
    }
    let p = load(path);
    if p.get("hitosPool").is_none() {
        fail(1, &tx!("cli.imp.not_a_pool", path = path));
    }
    p
}

fn show(s: &Suggestion) {
    match s.best() {
        Some(b) => println!("{:<28} {:<30} {:>3} %  {}{}", s.name, format!("{} ({})", b.name, b.id), b.score, tr(&b.reason),
            if s.automatic { format!(" · {}", tx!("cli.match.automatic")) } else { String::new() }),
        None => println!("{:<28} {:<30} {:>5}", s.name, "—", "—"),
    }
}

/// Asks on the console. 1..n picks a candidate (1 = the suggestion), n = new, i = ignore.
fn ask(s: &Suggestion) -> Decision {
    let stdin = std::io::stdin();
    loop {
        println!("\n{} ({})", s.name, s.id);
        for (i, c) in s.candidates.iter().enumerate() {
            println!("  {}) {} ({}) {} % · {}", i + 1, c.name, c.id, c.score, tr(&c.reason));
        }
        let pick = match s.candidates.len() {
            0 => String::new(),
            1 => tx!("cli.match.pick_one"),
            k => tx!("cli.match.pick_many", k = k),
        };
        print!("{pick}{}", tx!("cli.match.prompt"));
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            fail(1, &tx!("cli.match.eof"));
        }
        match line.trim().to_lowercase().as_str() {
            "n" | "nuevo" | "new" | "neu" => return Decision::New,
            "i" | "ignorar" | "ignore" | "ignorieren" => return Decision::Ignore,
            t => {
                if let Some(c) = t.parse::<usize>().ok().and_then(|k| s.candidates.get(k.wrapping_sub(1))) {
                    return Decision::Same(c.id.clone());
                }
                println!("{}", tx!("cli.match.not_understood", text = t));
            }
        }
    }
}

fn run_match(file: &str, pool_path: &str, args: &[String]) {
    let doc = load(file);
    let pool = load_pool(pool_path);
    let incoming: Vec<Value> = doc["resources"].as_array().cloned().unwrap_or_default();
    if incoming.is_empty() {
        println!("{}", tx!("cli.match.no_resources"));
        return;
    }
    let sugg = matching::suggest_all(&incoming, &matching::pool_resources(&pool));
    println!("\n{:<28} {:<30} {:>5}  {}", tx!("cli.match.col_imported"), tx!("cli.match.col_suggestion"), tx!("cli.match.col_score"), tx!("cli.match.col_reason"));
    for s in &sugg {
        show(s);
    }
    let decisions: Vec<(String, Decision)> = if let Some(m) = opt(args, "--mapa") {
        matching::read_map(&load(m)).unwrap_or_else(|e| failm(1, &e))
    } else if let Some(m) = opt(args, "--proponer-mapa") {
        write_json(m, &matching::proposal(&sugg, lang()));
        println!("\n{}", tx!("cli.match.map_written", map = m, file = file, pool = pool_path));
        return;
    } else if args.iter().any(|a| a == "--interactivo") {
        sugg.iter().map(|s| (s.id.clone(), if s.automatic { Decision::Same(s.best().unwrap().id.clone()) } else { ask(s) })).collect()
    } else {
        println!("\n{}", tx!("cli.match.nothing_yet"));
        return;
    };
    let applied = matching::apply_decisions(&doc, &pool, &decisions).unwrap_or_else(|e| failm(1, &e));
    for n in &applied.notes {
        println!("{}", tr(n));
    }
    let dry = args.iter().any(|a| a == "--dry-run");
    let mut ops = vec![];
    if Some(&applied.resources) != doc["resources"].as_array() {
        ops.push(json!({"op": "replace", "path": "/resources", "value": applied.resources}));
    }
    let before_asg = doc["assignments"].as_array().cloned().unwrap_or_default();
    if applied.assignments != before_asg {
        ops.push(json!({"op": "replace", "path": "/assignments", "value": applied.assignments}));
    }
    if !ops.is_empty() {
        crate::cmd_edit::commit(file, &doc, ops, &tx!("cli.label.match", pool = Path::new(pool_path).file_name().map_or(pool_path.into(), |n| n.to_string_lossy().into_owned())), args);
    } else {
        println!("{}", tx!("cli.match.no_change"));
    }
    if applied.pool != pool && !dry {
        write_json(pool_path, &applied.pool);
        println!("{}", tx!("cli.match.pool_updated", path = pool_path));
    }
}
