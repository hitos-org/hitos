// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Cross-project references (§5.5): `hitos ref add|list|refresh|remove` and `hitos publish`.
//! The core does not read files: referenced plans are read here and what was seen is saved in their cache.

use crate::cmd_edit::commit;
use crate::{fail, failm, load, opt};
use hitos_core::edit;
use hitos_core::reference::{refreshed, view};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "ref" => refs(args),
        "publish" => publish(args),
        "user" => user(args),
        "owner" => owner(args),
        "requests" => requests_cmd(args),
        _ => return false,
    }
    true
}

fn usage() -> ! {
    fail(2, &tx!("cli.usage.multi"))
}

fn has(args: &[String], f: &str) -> bool {
    args.iter().any(|a| a == f)
}

/// Positional arguments starting at `from`, skipping options and their values.
fn positionals(args: &[String], from: usize) -> Vec<&str> {
    const WITH_VALUE: [&str; 3] = ["--nombre", "--clave", "--by"];
    let mut out = vec![];
    let mut skip = false;
    for a in &args[from.min(args.len())..] {
        if skip {
            skip = false;
        } else if WITH_VALUE.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.as_str());
        }
    }
    out
}

/// Path of a referenced plan, relative to the folder of the plan that references it.
pub(crate) fn source_path(plan: &str, source: &str) -> PathBuf {
    Path::new(plan).parent().unwrap_or(Path::new("")).join(source)
}

/// `to` written relative to `plan`'s folder, with `/` (the file travels between systems).
pub(crate) fn relative(plan: &str, to: &str) -> String {
    let abs = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let base = abs(Path::new(plan)).parent().map(Path::to_path_buf).unwrap_or_default();
    let target = abs(Path::new(to));
    let (b, t): (Vec<Component>, Vec<Component>) = (base.components().collect(), target.components().collect());
    let same = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return target.display().to_string().replace('\\', "/");
    }
    let mut parts: Vec<String> = vec!["..".into(); b.len() - same];
    parts.extend(t[same..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

pub(crate) fn read_plan(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| tx!("cli.err.invalid_json", error = e))
}

/// Reads the referenced plans (by short name). With `all`, also manually refreshed ones;
/// `only` limits to one. A file that cannot be read arrives as `None` and the core decides.
pub(crate) fn read_refs(plan: &str, doc: &Value, all: bool, only: Option<&str>) -> BTreeMap<String, Option<Value>> {
    let mut out = BTreeMap::new();
    for r in doc["references"].as_array().into_iter().flatten() {
        let Some(name) = r["id"].as_str() else { continue };
        if only.is_some_and(|o| o != name) || (!all && only.is_none() && r["refresh"] == "manual") {
            continue;
        }
        let read = r["source"].as_str().and_then(|s| read_plan(&source_path(plan, s)).ok());
        out.insert(name.to_string(), read);
    }
    out
}

/// Operations that save what is now seen of each plan read, and the names of those that changed.
pub(crate) fn refresh_ops(doc: &Value, loaded: &BTreeMap<String, Option<Value>>) -> (Vec<Value>, Vec<String>) {
    let now = hitos_runtime::iso(hitos_runtime::now_secs());
    let mut ops = vec![];
    let mut names = vec![];
    for (i, cache) in refreshed(doc, loaded, &now) {
        let name = doc["references"][i]["id"].as_str().unwrap_or("").to_string();
        if let Ok(o) = edit::reference_cache(doc, &name, cache) {
            if !o.is_empty() {
                names.push(name);
                ops.extend(o);
            }
        }
    }
    (ops, names)
}

/// `.hitos` plans near `plan` (its folder, the parent and their subfolders, up to three levels),
/// to pick which to add as a reference without typing paths.
pub(crate) fn plans_near(plan: &str, doc: &Value) -> Vec<Value> {
    let own = std::fs::canonicalize(plan).ok();
    let abs = own.clone().unwrap_or_else(|| PathBuf::from(plan));
    let base = abs.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    // The parent folder, unless it is the drive root: a whole drive is not walked.
    let root = base.parent().filter(|p| p.parent().is_some()).map(Path::to_path_buf).unwrap_or_else(|| base.clone());
    let mut found = vec![];
    let mut stack = vec![(root, 0)];
    let mut seen_dirs = 0;
    while let Some((dir, depth)) = stack.pop() {
        seen_dirs += 1;
        if seen_dirs > 2000 {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if depth < 3 && !name.starts_with('.') && !["target", "node_modules", "dist"].contains(&name.as_str()) {
                    stack.push((p, depth + 1));
                }
            } else if name.ends_with(".hitos") && std::fs::canonicalize(&p).ok() != own && found.len() < 200 {
                found.push(p);
            }
        }
    }
    let mut out = vec![];
    for p in found {
        let Ok(d) = read_plan(&p) else { continue };
        let Some(id) = d["project"]["id"].as_str().filter(|_| d["items"].is_array()) else { continue };
        if doc["project"]["id"] == id {
            continue;
        }
        let published = d["items"].as_array().into_iter().flatten().filter(|i| i["publish"].is_object()).count();
        let referenced = doc["references"].as_array().into_iter().flatten().any(|r| r["project"] == id);
        out.push(json!({"path": relative(plan, &p.display().to_string()), "name": d["project"]["name"], "project": id,
            "published": published, "referenced": referenced}));
    }
    out.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    out
}

/// Operations to add `other` (path relative to the plan's folder, or absolute) as a reference.
pub(crate) fn add_ops(plan: &str, doc: &Value, other: &str, name: Option<&str>, l: hitos_core::Lang) -> Result<(Vec<Value>, String), String> {
    let t = |m: hitos_core::Msg| crate::lang::tr_in(l, &m);
    let path = if Path::new(other).is_absolute() { PathBuf::from(other) } else { source_path(plan, other) };
    let od = read_plan(&path).map_err(|e| t(hitos_core::msg!("cli.ref.cannot_read", path = other, error = e)))?;
    let project = od["project"]["id"].as_str().unwrap_or("");
    let name = name.map(String::from).unwrap_or_else(|| edit::reference_name(doc, od["project"]["name"].as_str().unwrap_or(project)));
    let mut cache = view(&od).map_err(|_| t(hitos_core::msg!("cli.ref.invalid_plan", path = other)))?;
    cache["readAt"] = json!(hitos_runtime::iso(hitos_runtime::now_secs()));
    let n = published_count(&cache);
    let ops = edit::reference_add(doc, &name, project, &relative(plan, &path.display().to_string()), Some(cache), false).map_err(t)?;
    let label = t(hitos_core::msg!("cli.ref.added", name = &name, other = od["project"]["name"].as_str().unwrap_or(other), n = n));
    Ok((ops, label))
}

fn published_count(cache: &Value) -> usize {
    cache["items"].as_array().into_iter().flatten().filter(|i| i["publish"].is_object()).count()
}

fn refs(args: &[String]) {
    let sub = args.get(1).map(String::as_str).unwrap_or("");
    let p = positionals(args, 2);
    let Some(&file) = p.first() else { usage() };
    let doc = load(file);
    match sub {
        "add" => {
            let Some(&other) = p.get(1) else { usage() };
            let od = read_plan(Path::new(other)).unwrap_or_else(|e| fail(1, &tx!("cli.ref.cannot_read", path = other, error = e)));
            let project = od["project"]["id"].as_str().unwrap_or("");
            let name = opt(args, "--nombre").cloned().unwrap_or_else(|| edit::reference_name(&doc, od["project"]["name"].as_str().unwrap_or(project)));
            let mut cache = view(&od).unwrap_or_else(|d| {
                crate::print_diags(&d);
                fail(1, &tx!("cli.ref.invalid_plan", path = other))
            });
            cache["readAt"] = json!(hitos_runtime::iso(hitos_runtime::now_secs()));
            let n = published_count(&cache);
            let ops = edit::reference_add(&doc, &name, project, &relative(file, other), Some(cache), has(args, "--manual")).unwrap_or_else(|e| failm(1, &e));
            commit(file, &doc, ops, &tx!("cli.ref.added", name = &name, other = od["project"]["name"].as_str().unwrap_or(other), n = n), args);
            if n == 0 {
                println!("{}", tx!("cli.ref.nothing_published", name = &name));
            }
        }
        "list" | "status" => {
            let list = doc["references"].as_array().cloned().unwrap_or_default();
            if list.is_empty() {
                println!("{}", tx!("cli.ref.none"));
                return;
            }
            let loaded = read_refs(file, &doc, true, None);
            for r in &list {
                let name = r["id"].as_str().unwrap_or("?");
                let state = match loaded.get(name) {
                    Some(Some(x)) if x["project"]["id"] != r["project"] => tx!("cli.ref.state_other"),
                    Some(Some(x)) => match refreshed(&json!({"references": [r]}), &BTreeMap::from([(name.to_string(), Some(x.clone()))]), "").first() {
                        Some((_, c)) if c["items"] == r["cache"]["items"] => tx!("cli.ref.state_ok"),
                        Some(_) => tx!("cli.ref.state_changed"),
                        None => tx!("cli.ref.state_invalid"),
                    },
                    _ => tx!("cli.ref.state_unreadable"),
                };
                let links = doc["links"].as_array().into_iter().flatten()
                    .filter(|l| [&l["from"], &l["to"]].iter().any(|e| e.as_str().is_some_and(|s| s.starts_with(&format!("{name}#")))))
                    .count();
                println!("{}", tx!("cli.ref.line", name = name, other = r["cache"]["name"].as_str().unwrap_or("-"), source = r["source"].as_str().unwrap_or("-"),
                    state = state, read = r["cache"]["readAt"].as_str().unwrap_or("-"), n = published_count(&r["cache"]), links = links,
                    mode = if r["refresh"] == "manual" { tx!("cli.ref.manual") } else { String::new() }));
            }
        }
        "refresh" => {
            let loaded = read_refs(file, &doc, p.get(1).is_some(), p.get(1).copied());
            if let Some(n) = p.get(1) {
                if !loaded.contains_key(*n) {
                    failm(1, &hitos_core::msg!("edit.no_reference", project = n));
                }
            }
            for (name, d) in &loaded {
                if d.is_none() {
                    eprintln!("{}", tx!("cli.ref.unreadable", name = name));
                }
            }
            let (ops, names) = refresh_ops(&doc, &loaded);
            if ops.is_empty() {
                println!("{}", tx!("cli.ref.up_to_date"));
                return;
            }
            commit(file, &doc, ops, &tx!("cli.ref.refreshed", names = names.join(", ")), args);
        }
        "remove" => {
            let Some(&name) = p.get(1) else { usage() };
            let ops = edit::reference_remove(&doc, name).unwrap_or_else(|e| failm(1, &e));
            commit(file, &doc, ops, &tx!("cli.ref.removed", name = name), args);
        }
        _ => usage(),
    }
}

fn publish(args: &[String]) {
    let p = positionals(args, 1);
    let Some(&file) = p.first() else { usage() };
    let doc = load(file);
    if has(args, "--sugerir") {
        let ops = edit::publish_suggested(&doc);
        if ops.is_empty() {
            println!("{}", tx!("cli.publish.nothing"));
            return;
        }
        let n = ops.len();
        commit(file, &doc, ops, &tx!("cli.publish.suggested", n = n), args);
        return;
    }
    let Some(&id) = p.get(1) else {
        let mut any = false;
        for it in doc["items"].as_array().into_iter().flatten().filter(|i| i["publish"].is_object()) {
            any = true;
            let as_ = if it["publish"]["as"] == "needs" { tx!("cli.publish.needs") } else { tx!("cli.publish.delivers") };
            println!("{:<8} {:<28} {:<10} {}", it["id"].as_str().unwrap_or(""), it["publish"]["key"].as_str().unwrap_or(""), as_, it["name"].as_str().unwrap_or(""));
        }
        if !any {
            println!("{}", tx!("cli.publish.none"));
        }
        return;
    };
    if has(args, "--quitar") {
        let ops = edit::unpublish(&doc, id).unwrap_or_else(|e| failm(1, &e));
        commit(file, &doc, ops, &tx!("cli.publish.removed", id = id), args);
        return;
    }
    let as_ = if has(args, "--necesita") { Some("needs") } else if has(args, "--entrega") { Some("delivers") } else { None };
    let ops = edit::publish(&doc, id, opt(args, "--clave").map(String::as_str), as_).unwrap_or_else(|e| failm(1, &e));
    let key = ops[0]["value"]["key"].as_str().unwrap_or("").to_string();
    let label = if ops[0]["value"]["as"] == "needs" { tx!("cli.publish.done_needs", id = id, key = key) } else { tx!("cli.publish.done", id = id, key = key) };
    commit(file, &doc, ops, &label, args);
}

/// `hitos user` shows the name you go by; `hitos user "Ana Pérez"` saves it on this computer.
fn user(args: &[String]) {
    match positionals(args, 1).first() {
        Some(name) => match crate::presence::set_user_name(name) {
            Ok(p) => println!("{}", tx!("cli.user.saved", name = name, path = p.display())),
            Err(e) => fail(3, &e),
        },
        None => println!("{}", tx!("cli.user.is", name = crate::who(args))),
    }
}

/// `hitos owner <plan> [name]` sets the plan's owner (by default, you); with --quitar it removes it.
fn owner(args: &[String]) {
    let p = positionals(args, 1);
    let Some(&file) = p.first() else { usage() };
    let doc = load(file);
    if has(args, "--quitar") {
        if doc["project"]["owner"].is_null() {
            println!("{}", tx!("cli.owner.none"));
            return;
        }
        commit(file, &doc, vec![hitos_core::ops::op("remove", "/project/owner", None)], &tx!("cli.owner.removed"), args);
        return;
    }
    let name = p.get(1).map(|s| s.to_string()).unwrap_or_else(|| crate::who(args));
    commit(file, &doc, vec![hitos_core::ops::op("add", "/project/owner", Some(json!(name)))], &tx!("cli.owner.set", name = &name), args);
}

/// `hitos requests <plan>`: what other plans ask of this one and the state of what this one asks;
/// `hitos requests <plan> accept|reject <n>` answers (n = number in the list).
fn requests_cmd(args: &[String]) {
    let p = positionals(args, 1);
    let Some(&file) = p.first() else { usage() };
    let doc = load(file);
    let l = crate::lang::lang();
    let list = crate::requests::incoming(file, &doc);
    match (p.get(1).copied(), p.get(2).and_then(|n| n.parse::<usize>().ok())) {
        (Some(a @ ("accept" | "reject" | "keep" | "unlink")), Some(n)) => {
            let Some(e) = list.get(n.wrapping_sub(1)) else { fail(1, &tx!("cli.rq.no_number", n = n)) };
            let (ops, label, answered) = crate::requests::answer(file, &doc, e["id"].as_str().unwrap_or(""), a, &crate::who(args), l).unwrap_or_else(|err| fail(1, &err));
            if !ops.is_empty() {
                commit(file, &doc, ops, &label, args);
            } else {
                println!("{label}");
            }
            if !args.iter().any(|x| x == "--dry-run") {
                crate::requests::save(file, &answered).unwrap_or_else(|err| fail(3, &err.to_string()));
            }
        }
        (None, _) => {
            if list.is_empty() {
                println!("{}", tx!("cli.rq.none_in"));
            }
            for (i, e) in list.iter().enumerate() {
                let key = if e["state"] == "pending" { "cli.rq.line_pending" } else { "cli.rq.line_removed" };
                println!("{:>3}. {}", i + 1, crate::lang::tr(&hitos_core::Msg::new(key)
                    .arg("plan", e["from"]["name"].as_str().unwrap_or("?").to_string())
                    .arg("owner", e["from"]["owner"].as_str().unwrap_or("?").to_string())
                    .arg("a", e["link"]["fromName"].as_str().unwrap_or("?").to_string())
                    .arg("b", format!("{} {}", e["link"]["to"].as_str().unwrap_or(""), e["link"]["toName"].as_str().unwrap_or("")))));
            }
            let states = crate::requests::outgoing_states(file, &doc);
            for (k, v) in states.as_object().into_iter().flatten() {
                let st = match v.as_str() {
                    Some("accepted") => tx!("cli.rq.st_accepted"),
                    Some("rejected") => tx!("cli.rq.st_rejected"),
                    Some("pending") => tx!("cli.rq.st_pending"),
                    _ => tx!("cli.rq.st_unsent"),
                };
                println!("{}", tx!("cli.rq.out_line", link = k.replace("->", " → "), state = st));
            }
        }
        _ => usage(),
    }
}
