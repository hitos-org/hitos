// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Plan review: `hitos review`. Exact engine checks (structure, scheduling,
//! resources and tracking), grouped by category. Exits with 0 even with findings; with 1 if the
//! plan cannot be scheduled.

use crate::lang::lang;
use crate::{fail, load, opt, print_diags};
use hitos_core::review::{category_name, review, severity_name, ReviewOptions, CATEGORIES, SEVERITIES};
use hitos_core::Lang;
use serde_json::Value;
use std::collections::BTreeMap;
use std::process::exit;

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    if cmd != "review" {
        return false;
    }
    let Some(file) = args.get(1).filter(|a| !a.starts_with('-')) else { fail(2, &tx!("cli.usage.review")) };
    let mut o = ReviewOptions::default();
    // `--only` arrives as `--solo` (normalized alias). The English name or any of the three languages is accepted.
    if let Some(list) = opt(args, "--solo") {
        let mut cats = vec![];
        for x in list.split(',').map(fold).filter(|s| !s.is_empty()) {
            let found = CATEGORIES.iter().find(|c| **c == x || Lang::ALL.iter().any(|l| fold(&category_name(c, *l)) == x));
            match found {
                Some(c) => cats.push(c.to_string()),
                None => fail(2, &tx!("cli.review.bad_only", value = x, list = CATEGORIES.join(", "))),
            }
        }
        o.only = Some(cats);
    }
    if let Some(m) = opt(args, "--min") {
        let m = fold(m);
        let found = SEVERITIES.iter().find(|s| **s == m || Lang::ALL.iter().any(|l| fold(&severity_name(s, *l)) == m));
        match found {
            Some(s) => o.min_severity = Some(s.to_string()),
            None => fail(2, &tx!("cli.review.bad_min", value = m)),
        }
    }
    let doc = load(file);
    let r = review(&doc, &o, lang()).unwrap_or_else(|d| {
        print_diags(&d);
        exit(1)
    });
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
        return true;
    }
    print!("{}", text(&doc, &r));
    true
}

/// Lowercase and without accents: `Programación` = `programacion`.
fn fold(s: &str) -> String {
    s.trim().to_lowercase().chars().map(|c| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' | 'ö' => 'o',
        'ú' | 'ü' => 'u',
        'ä' => 'a',
        o => o,
    }).collect()
}

/// Output for people: summary and findings grouped by category, in order of severity and row.
fn text(doc: &Value, r: &Value) -> String {
    let l = lang();
    let rows: BTreeMap<&str, usize> = hitos_core::model::outline_order(doc).into_iter().enumerate().map(|(n, id)| (id, n + 1)).collect();
    let s = &r["summary"];
    let name = doc["project"]["name"].as_str().unwrap_or("");
    let n = |k: &str| s[k].as_u64().unwrap_or(0);
    let mut out = String::new();
    out.push_str(&tx!("cli.review.header", name = name, errors = n("errors"), warnings = n("warnings"), infos = n("infos")));
    out.push('\n');
    let findings = r["findings"].as_array().cloned().unwrap_or_default();
    if findings.is_empty() {
        out.push_str(&tx!("cli.review.none"));
        out.push('\n');
        return out;
    }
    let item_ref = |id: &str| match rows.get(id) {
        Some(k) => format!("#{k} {id}"),
        None => id.to_string(),
    };
    for cat in CATEGORIES {
        let list: Vec<&Value> = findings.iter().filter(|f| f["category"] == cat).collect();
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{} ({})\n", category_name(cat, l), list.len()));
        for f in list {
            let sev = severity_name(f["severity"].as_str().unwrap_or(""), l);
            let at = f["item"].as_str().map(item_ref).unwrap_or_default();
            out.push_str(&format!("  {sev:<9} {} {at}{}{}\n", f["code"].as_str().unwrap_or(""), if at.is_empty() { "" } else { "  " }, f["message"].as_str().unwrap_or("")));
            if let Some(items) = f["items"].as_array().filter(|_| f["item"].is_null() || f["code"] == "HIT-V006") {
                let ids: Vec<String> = items.iter().filter_map(Value::as_str).map(item_ref).collect();
                let shown = if ids.len() > 12 { format!("{}, … (+{})", ids[..12].join(", "), ids.len() - 12) } else { ids.join(", ") };
                out.push_str(&format!("            {}\n", tx!("cli.review.items", list = shown)));
            }
            if let Some(h) = f["hint"].as_str() {
                out.push_str(&format!("            → {h}\n"));
            }
        }
    }
    out
}
