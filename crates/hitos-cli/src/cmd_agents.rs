// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Agents: the plan's MCP server and proposal inbox.

use crate::{fail, load, opt, runtime, state_text, subject, who};
use hitos_core::input_hash;
use hitos_runtime::agents::{impact, new_token, serve_http, McpServer};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "mcp" => mcp(args),
        "proposals" => proposals(args),
        "ask" => ask(args),
        _ => return false,
    }
    true
}

/// `hitos ask plan.hitos "question" [--agente alias] [--rol reviewer]`: asks an agent something now. What it
/// proposes goes to the inbox (`hitos proposals`); the plan does not change.
fn ask(args: &[String]) {
    let file = crate::cmd_edit::need(args, 1, "cli.what.plan_file");
    let text = crate::cmd_edit::need(args, 2, "cli.what.question");
    let doc = crate::load(file);
    let mut rt = hitos_runtime::Runtime::open(std::path::Path::new(file), &doc, crate::opt(args, "--state").map(std::path::Path::new)).unwrap_or_else(|e| crate::fail(3, &e));
    rt.lang = crate::lang::lang();
    let alias = match crate::opt(args, "--agente") {
        Some(a) => a.clone(),
        None => rt.agent_aliases().first().map(|x| x.0.clone()).unwrap_or_else(|| crate::fail(2, &tx!("cli.ask.no_agent", file = rt.dir.join("connectors.json").display().to_string()))),
    };
    let v = rt.ask(&doc, &alias, text, crate::opt(args, "--rol").map(String::as_str)).unwrap_or_else(|e| crate::fail(1, &e));
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return;
    }
    if let Some(s) = v["summary"].as_str() {
        println!("{s}");
    }
    for q in v["questions"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        println!("? {q}");
    }
    for p in v["proposals"].as_array().into_iter().flatten() {
        println!("  #{} {} ({})", p["id"].as_str().unwrap_or(""), p["title"].as_str().unwrap_or(""), p["status"].as_str().unwrap_or(""));
    }
    if let Some(n) = v["note"].as_str() {
        println!("{n}");
    }
}

fn clean(doc: &Value) -> Value {
    let mut d = doc.clone();
    if let Some(o) = d.as_object_mut() {
        o.shift_remove("computed");
    }
    d
}

fn mcp(args: &[String]) {
    let Some(file) = args.get(1).filter(|a| !a.starts_with('-')) else { fail(2, &crate::usage()) };
    let doc = load(file);
    let rt = runtime(file, &doc, args);
    // `--task` arrives as `--tarea` (normalized alias).
    let task = opt(args, "--tarea").map(|id| rt.task(id).unwrap_or_else(|| fail(1, &tx!("cli.agents.no_task", id = id, dir = rt.dir.join("tasks").display()))));
    if let Some(addr) = opt(args, "--http") {
        let l = std::net::TcpListener::bind(addr).unwrap_or_else(|e| fail(3, &tx!("cli.agents.cannot_listen", addr = addr, error = e)));
        let at = l.local_addr().map_or(addr.clone(), |a| a.to_string());
        // Without --token or --task one is generated: the server is never left open without authentication.
        let token = opt(args, "--token").cloned().or_else(|| task.is_none().then(new_token));
        eprintln!("{}", tx!("cli.agents.mcp_at", url = format!("http://{at}/mcp")));
        match (&token, &task) {
            (Some(t), _) => eprintln!("{}", tx!("cli.agents.header", header = format!("Authorization: Bearer {t}"))),
            (None, Some(t)) => eprintln!("{}", tx!("cli.agents.task_token", id = t["taskId"].as_str().unwrap_or(""), token = t["access"]["mcp"]["token"].as_str().unwrap_or(""))),
            _ => {}
        }
        serve_http(l, rt, task, token);
        return;
    }
    // stdio: one JSON-RPC message per line; standard output is for the protocol only.
    let mut server = McpServer { rt, task };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = server.handle(&line) {
            if writeln!(out, "{resp}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

fn delta(v: &Value) -> String {
    v.as_f64().map_or("?".into(), |d| tx!("cli.unit.days", n = crate::decimal(format!("{d:+}"))))
}

fn print_impact(i: &Value) {
    if i["valid"] != true {
        println!("  {}", tx!("cli.agents.invalid", error = i["error"].as_str().unwrap_or("")));
        return;
    }
    println!("  {}", tx!("cli.main.plan_finish", finish = format!("{} → {} ({})", i["finishBefore"].as_str().unwrap_or(""), i["finishAfter"].as_str().unwrap_or(""), delta(&i["deltaDays"]))));
    if let Some(v) = i["finishVarianceDaysAfter"].as_f64() {
        println!("  {}", tx!("cli.agents.variance_after", delta = delta(&serde_json::json!(v))));
    }
    for e in i["events"].as_array().into_iter().flatten() {
        let what = match (e["before"].as_str(), e["after"].as_str(), e["deadline"].as_str()) {
            (Some(a), Some(b), _) => format!("{a} → {b}"),
            (_, _, Some(d)) => tx!("cli.agents.deadline_finish", deadline = d, finish = e["finish"].as_str().unwrap_or("")),
            _ => e["critical"].as_bool().map_or(String::new(), |c| if c { tx!("cli.agents.enters_critical") } else { tx!("cli.agents.leaves_critical") }),
        };
        let name = e["name"].as_str().map_or(String::new(), |n| format!(" {n}"));
        let d = e["deltaDays"].as_f64().map_or(String::new(), |d| format!(" ({})", delta(&serde_json::json!(d))));
        println!("    {} {}{name}: {what}{d}", e["type"].as_str().unwrap_or(""), subject(&e["subject"]));
    }
    let n = i["eventCount"].as_u64().unwrap_or(0);
    println!("  {}", tx!("cli.agents.total_events", n = n));
}

fn proposals(args: &[String]) {
    let (Some(sub), Some(file)) = (args.get(1), args.get(2)) else { fail(2, &crate::usage()) };
    let doc = load(file);
    let rt = runtime(file, &doc, args);
    let as_json = args.iter().any(|a| a == "--json");
    let id = || args.get(3).filter(|a| !a.starts_with('-')).cloned().unwrap_or_else(|| fail(2, &crate::usage()));
    match sub.as_str() {
        "list" => {
            let all = rt.proposals();
            if as_json {
                println!("{}", serde_json::to_string_pretty(&all).unwrap());
                return;
            }
            if all.is_empty() {
                println!("{}", tx!("cli.agents.inbox_empty"));
            }
            for p in &all {
                let i = &p["impact"];
                let effect = if i["valid"] == true { tx!("cli.agents.finish_effect", finish = i["finishAfter"].as_str().unwrap_or(""), delta = delta(&i["deltaDays"])) } else { tx!("cli.state.invalid") };
                println!("{:>4} {:<9} {:<28} {}  · {}", p["id"].as_str().unwrap_or(""), state_text(p["status"].as_str().unwrap_or("")), effect,
                    p["title"].as_str().unwrap_or(""), tx!("cli.agents.task_ref", id = p["taskId"].as_str().map_or("", |t| t.get(..12).unwrap_or(t))));
            }
        }
        "show" => {
            let p = rt.proposal(&id()).unwrap_or_else(|e| fail(1, &e));
            let current = impact(&doc, &ops_of(&p), crate::lang::lang());
            let changed = p["impact"]["planHash"] != json!(input_hash(&clean(&doc)));
            if as_json {
                println!("{}", serde_json::to_string_pretty(&json!({"proposal": p, "currentImpact": changed.then_some(&current)})).unwrap());
                return;
            }
            println!("{}", tx!("cli.agents.proposal_head", id = p["id"].as_str().unwrap_or(""), title = p["title"].as_str().unwrap_or(""), status = state_text(p["status"].as_str().unwrap_or(""))));
            let agent = &p["result"]["agent"];
            println!("{}", tx!("cli.agents.agent", name = agent["name"].as_str().unwrap_or("?"), model = agent["model"].as_str().unwrap_or(""), task = p["taskId"].as_str().unwrap_or("")));
            println!("{}", tx!("cli.agents.summary", text = p["result"]["summary"].as_str().unwrap_or("")));
            if let Some(r) = p["result"].get("report").filter(|r| r.is_object()) {
                print!("{}", hitos_runtime::agents::report_text(r, crate::lang::lang()));
            }
            println!("{}", tx!("cli.agents.why", text = p["rationale"].as_str().unwrap_or("")));
            println!("{}", tx!("cli.agents.changes"));
            for c in p["changes"].as_array().into_iter().flatten() {
                let v = c.get("value").map_or(String::new(), |v| format!(" = {v}"));
                println!("  {} {}{v}\n      {}", c["op"].as_str().unwrap_or(""), c["path"].as_str().unwrap_or(""), c["reason"].as_str().unwrap_or(""));
            }
            if let Some(d) = p["claimed"]["finishDeltaDays"].as_f64() {
                println!("{}", tx!("cli.agents.claimed", delta = delta(&serde_json::json!(d))));
            }
            println!("{}", tx!("cli.agents.engine_impact"));
            print_impact(&p["impact"]);
            if changed {
                println!("{}", tx!("cli.agents.plan_changed"));
                print_impact(&current);
            }
            if let Some(by) = p["decidedBy"].as_str() {
                println!("{}", tx!("cli.agents.decided_by", by = by, at = p["decidedAt"].as_str().unwrap_or("")));
            }
        }
        "report" => {
            let arg = args.get(3).filter(|a| !a.starts_with('-')).map_or("", |s| s.as_str());
            let r = rt.report(arg).unwrap_or_else(|e| fail(1, &e));
            if as_json {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return;
            }
            print!("{}", hitos_runtime::agents::report_text(&r["report"], crate::lang::lang()));
            let ids: Vec<&str> = r["proposals"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if !ids.is_empty() {
                println!("{}", tx!("cli.agents.report_proposals", list = ids.join(", "), file = file));
            }
        }
        "accept" => {
            let mut p = rt.proposal(&id()).unwrap_or_else(|e| fail(1, &e));
            if !matches!(p["status"].as_str(), Some("pending" | "invalid")) {
                fail(1, &tx!("cli.agents.only_pending", id = p["id"].as_str().unwrap_or(""), status = state_text(p["status"].as_str().unwrap_or(""))));
            }
            let ops_list = ops_of(&p);
            let hash = json!(input_hash(&clean(&doc)));
            let mut imp = p["impact"].clone();
            if imp["planHash"] != hash {
                imp = impact(&doc, &ops_list, crate::lang::lang());
                println!("{}", tx!("cli.agents.recalculated"));
                print_impact(&imp);
            }
            if imp["valid"] != true {
                if !args.iter().any(|a| a == "--dry-run") {
                    p["status"] = json!("invalid");
                    p["reason"] = imp["error"].clone();
                    p["impact"] = imp.clone();
                    rt.save_proposal(&p).unwrap_or_else(|e| fail(3, &e));
                }
                fail(1, &tx!("cli.agents.cannot_apply", error = imp["error"].as_str().unwrap_or("")));
            }
            let label = tx!("cli.label.proposal", id = p["id"].as_str().unwrap_or(""), title = p["title"].as_str().unwrap_or(""));
            crate::cmd_edit::commit(file, &doc, ops_list, &label, args);
            if args.iter().any(|a| a == "--dry-run") {
                return;
            }
            p["status"] = json!("accepted");
            p["decidedBy"] = json!(who(args));
            p["decidedAt"] = json!(hitos_runtime::iso(hitos_runtime::now_secs()));
            p["appliedImpact"] = imp;
            rt.save_proposal(&p).unwrap_or_else(|e| fail(3, &e));
            println!("{}", tx!("cli.agents.accepted", id = p["id"].as_str().unwrap_or(""), file = file));
        }
        "reject" => {
            let mut p = rt.proposal(&id()).unwrap_or_else(|e| fail(1, &e));
            if !matches!(p["status"].as_str(), Some("pending" | "invalid")) {
                fail(1, &tx!("cli.agents.already", id = p["id"].as_str().unwrap_or(""), status = state_text(p["status"].as_str().unwrap_or(""))));
            }
            p["status"] = json!("rejected");
            p["decidedBy"] = json!(who(args));
            p["decidedAt"] = json!(hitos_runtime::iso(hitos_runtime::now_secs()));
            if let Some(r) = opt(args, "--motivo") {
                p["rejectReason"] = json!(r);
            }
            rt.save_proposal(&p).unwrap_or_else(|e| fail(3, &e));
            println!("{}", tx!("cli.agents.rejected", id = p["id"].as_str().unwrap_or("")));
        }
        _ => fail(2, &crate::usage()),
    }
}

fn ops_of(p: &Value) -> Vec<Value> {
    p["ops"].as_array().cloned().unwrap_or_default()
}
