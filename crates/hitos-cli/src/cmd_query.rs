// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! SQL queries on the plan: `hitos query`. The scheduled plan is loaded into an in-memory SQLite database
//! that becomes read-only before querying; querying never modifies the file or the schedule.

use crate::lang::tr;
use crate::{diag_text, driver_text, fail, load, opt, run};
use hitos_core::calendar::{format_instant, parse_duration};
use hitos_core::model::Kind;
use hitos_core::resources::ResourceType;
use hitos_core::schedule::{Driver, Schedule};
use hitos_core::{schedule, Msg, Options};
use rusqlite::types::Value as Sql;
use rusqlite::{params_from_iter, Connection};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Beyond this many rows the transitive closure (upstream/downstream) is not fully loaded: only rows for the IDs
/// the query quotes.
const CLOSURE_CAP: usize = 1_000_000;

/// Table, catalog key of a one-line description, and schema.
const TABLES: &[(&str, &str, &str)] = &[
    ("project", "cli.query.t.project",
     "CREATE TABLE project(id TEXT, name TEXT, start TEXT, finish TEXT, status_date TEXT, currency TEXT, cost REAL,
      baseline_finish TEXT, finish_variance_days REAL)"),
    ("items", "cli.query.t.items",
     "CREATE TABLE items(id TEXT PRIMARY KEY, name TEXT, type TEXT, parent TEXT, level INTEGER, wbs_order INTEGER,
      duration_min INTEGER, duration_days REAL, calendar TEXT, constraint_type TEXT, constraint_date TEXT, deadline TEXT,
      actual_start TEXT, actual_finish TEXT, percent_complete INTEGER, class TEXT)"),
    ("computed", "cli.query.t.computed",
     "CREATE TABLE computed(item_id TEXT PRIMARY KEY, start TEXT, finish TEXT, late_start TEXT, late_finish TEXT,
      total_slack_min INTEGER, total_slack_days REAL, free_slack_min INTEGER, critical INTEGER, driver_kind TEXT,
      driver_from TEXT, driver_type TEXT, driver_text TEXT, cost REAL, actual_cost REAL, work_hours REAL,
      baseline_start TEXT, baseline_finish TEXT, start_variance_days REAL, finish_variance_days REAL)"),
    ("links", "cli.query.t.links",
     "CREATE TABLE links(from_id TEXT, to_id TEXT, type TEXT, lag TEXT)"),
    ("resources", "cli.query.t.resources",
     "CREATE TABLE resources(id TEXT PRIMARY KEY, name TEXT, type TEXT, kind TEXT, max_units REAL, calendar TEXT,
      work_hours REAL, cost REAL, peak_percent INTEGER, overallocated_days INTEGER)"),
    ("assignments", "cli.query.t.assignments",
     "CREATE TABLE assignments(task_id TEXT, resource_id TEXT, units REAL, work_hours REAL, cost REAL)"),
    ("critical_path", "cli.query.t.critical_path",
     "CREATE TABLE critical_path(seq INTEGER PRIMARY KEY, id TEXT, name TEXT, type TEXT, start TEXT, finish TEXT,
      total_slack_days REAL)"),
    ("drivers", "cli.query.t.drivers",
     "CREATE TABLE drivers(item_id TEXT PRIMARY KEY, kind TEXT, from_id TEXT, type TEXT, text TEXT)"),
    ("upstream", "cli.query.t.upstream",
     "CREATE TABLE upstream(item_id TEXT, ancestor_id TEXT, distance INTEGER, PRIMARY KEY(item_id, ancestor_id)) WITHOUT ROWID"),
    ("downstream", "cli.query.t.downstream",
     "CREATE TABLE downstream(item_id TEXT, descendant_id TEXT, distance INTEGER, PRIMARY KEY(item_id, descendant_id)) WITHOUT ROWID"),
    ("events", "cli.query.t.events",
     "CREATE TABLE events(type TEXT, subject TEXT, delta_days REAL, before TEXT, after TEXT, data TEXT)"),
    ("impact", "cli.query.t.impact",
     "CREATE TABLE impact(item_id TEXT, start_before TEXT, start_after TEXT, finish_before TEXT, finish_after TEXT,
      total_slack_days_before REAL, total_slack_days_after REAL, finish_delta_days REAL)"),
];

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    if cmd == "costs" {
        costs(args);
        return true;
    }
    if matches!(cmd, "week" | "semana" | "woche") {
        week(args);
        return true;
    }
    if cmd != "query" {
        return false;
    }
    let mut pos = vec![];
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if matches!(a.as_str(), "--antes" | "--impacto") {
            i += 2;
            continue;
        }
        if a == "-" || !a.starts_with('-') {
            pos.push(a.clone());
        }
        i += 1;
    }
    let tables = args.iter().any(|a| a == "--tablas");
    let Some(file) = pos.first() else { fail(2, &tx!("cli.usage.query")) };
    let sql = match pos.get(1).map(String::as_str) {
        Some("-") => {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).unwrap_or_else(|e| fail(3, &tx!("cli.query.cannot_read", error = e)));
            s
        }
        Some(s) => s.to_string(),
        None if tables => String::new(),
        None => fail(2, &tx!("cli.usage.query")),
    };
    let doc = load(file);
    let (s, _) = run(&doc);
    let before = opt(args, "--antes").map(|p| load(p));
    let impact = opt(args, "--impacto").map(|x| {
        let Some((id, delay)) = x.split_once('=') else { fail(2, &tx!("cli.query.impact_format")) };
        (id.to_string(), delay.to_string())
    });
    let db = build(&doc, &s, before.as_ref(), impact.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), &sql).unwrap_or_else(|e| fail(1, &e));
    for n in &db.notes {
        eprintln!("{} {n}", tx!("cli.sev.warning"));
    }
    if tables {
        print_tables(&db.conn);
        return true;
    }
    let (cols, rows) = query(&db.conn, &sql).unwrap_or_else(|e| fail(2, &e));
    if args.iter().any(|a| a == "--json") {
        println!("{}", to_json(&cols, &rows));
    } else if args.iter().any(|a| a == "--csv") {
        print!("{}", to_csv(&cols, &rows));
    } else {
        print!("{}", to_text(&cols, &rows));
    }
    true
}

/// `hitos costs`: cost by period (§7.9.1), with running totals and the baseline: the S curve as a table.
/// Weekly overview (§7.14): what each person has this week and the next ones; with `--eml`, one e-mail
/// draft per person in a folder (nothing is sent).
fn week(args: &[String]) {
    use hitos_core::week::{eml, week, Role, DEFAULT_WEEKS};
    let Some(file) = args.get(1).filter(|a| !a.starts_with('-')) else { fail(2, &tx!("cli.usage.week")) };
    let doc = load(file);
    let (sch, _) = run(&doc);
    let date = opt(args, "--fecha").cloned().unwrap_or_else(crate::cmd_import::today);
    let today = hitos_core::calendar::parse_instant(&date).map(|x| x.0.div_euclid(1440)).unwrap_or_else(|| fail(2, &tx!("cli.costs.bad_date", value = date)));
    let weeks = opt(args, "--semanas").map_or(DEFAULT_WEEKS, |n| n.parse().ok().filter(|n| (1..=26).contains(n)).unwrap_or_else(|| fail(2, &tx!("cli.usage.week"))));
    let lang = crate::lang::lang();
    let v = week(&doc, &sch, Some(today), weeks, lang).unwrap_or_else(|m| fail(2, &tr(&m)));
    let person = opt(args, "--persona");
    let has = |list: &str, p: &str| v[list].as_array().into_iter().flatten().any(|x| x["id"] == p);
    if let Some(p) = person {
        if !has("owners", p) && !has("workers", p) {
            fail(1, &tx!("cli.week.no_person", id = p));
        }
    }
    // Drafts for the responsible people (by default) or for whoever does the work.
    let role = opt(args, "--para").map_or(Role::Owner, |r| Role::parse(r).unwrap_or_else(|| fail(2, &tx!("cli.usage.week"))));
    if let Some(dir) = opt(args, "--eml") {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = dir, error = e)));
        let from = v["weeks"][0]["from"].as_str().unwrap_or("").to_string();
        let mut n = 0;
        for p in v[if role == Role::Owner { "owners" } else { "workers" }].as_array().into_iter().flatten() {
            let id = p["id"].as_str().unwrap_or("");
            if person.is_some_and(|x| x != id) {
                continue;
            }
            let Some(text) = eml(&doc, &v, id, role, lang) else { continue };
            let safe: String = id.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            let path = std::path::Path::new(dir).join(format!("{from}-{safe}.eml"));
            std::fs::write(&path, text).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = path.display(), error = e)));
            println!("{}", tx!("cli.week.eml_written", path = path.display(), name = p["name"].as_str().unwrap_or(id)));
            n += 1;
        }
        if n == 0 {
            println!("{}", tx!("cli.week.nothing"));
        }
        return;
    }
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return;
    }
    let mine = |i: &Value| person.map_or(true, |p| i["responsible"]["id"] == p.as_str() || i["assigned"].as_array().is_some_and(|a| a.iter().any(|r| r["id"] == p.as_str())));
    let items: Vec<&Value> = v["items"].as_array().into_iter().flatten().filter(|i| mine(i)).collect();
    if items.is_empty() {
        println!("{}", tx!("cli.week.nothing"));
        return;
    }
    let cols = [tx!("cli.week.status"), tx!("cli.week.task"), tx!("cli.week.assigned"), tx!("cli.week.responsible"), tx!("cli.week.note")];
    for k in -1..weeks as i64 {
        let rows: Vec<Vec<Sql>> = items
            .iter()
            .filter(|i| i["week"] == k)
            .map(|i| {
                let does: Vec<&str> = i["assigned"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str()).collect();
                let owner = match (i["responsible"]["name"].as_str(), i["responsibleSource"].as_str()) {
                    (Some(n), Some("phase")) => tx!("cli.week.from_phase", name = n),
                    (Some(n), _) => n.to_string(),
                    _ => String::new(),
                };
                vec![s(&status_text(i["status"].as_str().unwrap_or(""))), s(i["name"].as_str().unwrap_or("")), s(&does.join(", ")), s(&owner), s(i["note"].as_str().unwrap_or(""))]
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        let title = match k {
            -1 => tx!("cli.week.earlier"),
            _ => tx!("cli.week.title", from = v["weeks"][k as usize]["from"].as_str().unwrap_or(""), to = v["weeks"][k as usize]["to"].as_str().unwrap_or("")),
        };
        println!("{title}");
        print!("{}", to_text(&cols, &rows));
        println!();
    }
}

fn status_text(s: &str) -> String {
    match s {
        "done" => tx!("cli.week.st.done"),
        "blocked" => tx!("cli.week.st.blocked"),
        "late" => tx!("cli.week.st.late"),
        "inProgress" => tx!("cli.week.st.in_progress"),
        "waiting" => tx!("cli.week.st.waiting"),
        _ => tx!("cli.week.st.not_started"),
    }
}

fn costs(args: &[String]) {
    use hitos_core::usage::Step;
    let Some(file) = args.get(1).filter(|a| !a.starts_with('-')) else { fail(2, &tx!("cli.usage.costs")) };
    let doc = load(file);
    let (sch, _) = run(&doc);
    let step = Step::parse(opt(args, "--paso").map_or("month", String::as_str)).filter(|x| *x != Step::All).unwrap_or_else(|| fail(2, &tx!("cli.usage.costs")));
    let day = |k: &str| opt(args, k).map(|v| hitos_core::calendar::parse_instant(v).map(|x| x.0.div_euclid(1440)).unwrap_or_else(|| fail(2, &tx!("cli.costs.bad_date", value = v))));
    let Some((lo, hi)) = hitos_core::cost::cost_range(&sch) else {
        println!("{}", tx!("cli.costs.none"));
        return;
    };
    let (from, to) = (day("--desde").unwrap_or(lo), day("--hasta").unwrap_or(hi));
    if to < from {
        fail(2, &tx!("cli.costs.bad_range"));
    }
    let v = hitos_core::cost::by_period(&sch, from, to, step);
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return;
    }
    let base = v.get("cumBaseline").is_some();
    let mut cols = vec![tx!("cli.costs.period"), tx!("cli.costs.cost"), tx!("cli.costs.cum"), tx!("cli.costs.actual_cum")];
    if base {
        cols.push(tx!("cli.costs.baseline_cum"));
    }
    let n = |k: &str, i: usize| v[k][i].as_f64().map_or(Sql::Null, Sql::Real);
    let rows: Vec<Vec<Sql>> = v["periods"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, p)| {
            let (a, b) = (p["start"].as_str().unwrap_or(""), p["end"].as_str().unwrap_or(""));
            let mut r = vec![s(&if a == b { a.to_string() } else { format!("{a} – {b}") }), n("cost", i), n("cumCost", i), n("cumActual", i)];
            if base {
                r.push(n("cumBaseline", i));
            }
            r
        })
        .collect();
    if args.iter().any(|a| a == "--csv") {
        print!("{}", to_csv(&cols, &rows));
        return;
    }
    print!("{}", to_text(&cols, &rows));
    let t = &v["totals"];
    let m = |k: &str| format!("{:.2}", t[k].as_f64().unwrap_or(0.0));
    println!("{}", tx!("cli.costs.totals", cost = m("cost"), actual = m("actual"), remaining = m("remaining")));
    println!("{}", tx!("cli.costs.by_kind", internal = m("internal"), external = m("external"), fixed = m("fixed")));
    println!("{}", tx!("cli.costs.note"));
}

pub struct Db {
    pub conn: Connection,
    /// Warnings for the user, e.g. a capped transitive closure.
    pub notes: Vec<String>,
}

fn text(v: &Value) -> Sql {
    v.as_str().map_or(Sql::Null, |s| Sql::Text(s.to_string()))
}
fn opt_t(t: Option<i64>) -> Sql {
    t.map_or(Sql::Null, |t| Sql::Text(format_instant(t)))
}
fn t(t: i64) -> Sql {
    Sql::Text(format_instant(t))
}
fn s(x: &str) -> Sql {
    Sql::Text(x.to_string())
}
fn real(x: f64) -> Sql {
    Sql::Real(x)
}
fn money(c: i64) -> Sql {
    Sql::Real(c as f64 / 100.0)
}

fn insert(conn: &Connection, table: &str, rows: impl IntoIterator<Item = Vec<Sql>>) -> rusqlite::Result<()> {
    let mut st: Option<rusqlite::CachedStatement> = None;
    for r in rows {
        if st.is_none() {
            let marks = vec!["?"; r.len()].join(",");
            st = Some(conn.prepare_cached(&format!("INSERT INTO {table} VALUES ({marks})"))?);
        }
        st.as_mut().unwrap().execute(params_from_iter(r))?;
    }
    Ok(())
}

/// Builds the in-memory database and makes it read-only. `sql` decides whether the transitive closure is computed.
pub fn build(doc: &Value, sch: &Schedule, before: Option<&Value>, impact: Option<(&str, &str)>, sql: &str) -> Result<Db, String> {
    let e = |e: rusqlite::Error| tx!("cli.query.db_error", error = e);
    let conn = Connection::open_in_memory().map_err(e)?;
    for (_, _, ddl) in TABLES {
        conn.execute_batch(ddl).map_err(e)?;
    }
    let mut notes = vec![];
    conn.execute_batch("BEGIN").map_err(e)?;
    let plan = &sch.plan;
    let pcal = &plan.calendars[&plan.calendar];
    let pday = pcal.minutes_per_day.max(1) as f64;
    let project = &doc["project"];
    let total = sch.costs.get("");
    let bl_finish = plan.baseline.as_ref().and_then(|b| b.items.values().map(|x| x.1).max());
    insert(&conn, "project", [vec![
        text(&project["id"]), text(&project["name"]), t(plan.start), t(sch.finish), opt_t(plan.status_date),
        plan.currency.as_deref().map_or(Sql::Null, s), total.map_or(Sql::Null, |c| money(c.cost)), opt_t(bl_finish),
        bl_finish.map_or(Sql::Null, |f| real(pcal.work_between(f, sch.finish) as f64 / pday)),
    ]]).map_err(e)?;

    // Items: what is written comes from the document; what is interpreted, from the plan.
    let docs: BTreeMap<&str, (usize, &Value)> = doc["items"].as_array().into_iter().flatten().enumerate()
        .filter_map(|(k, v)| v["id"].as_str().map(|id| (id, (k + 1, v)))).collect();
    let parent: BTreeMap<&str, &str> = plan.items.iter().filter_map(|i| i.parent.as_deref().map(|p| (i.id.as_str(), p))).collect();
    let critical: BTreeSet<&str> = sch.critical.iter().map(String::as_str).collect();
    let mut items = vec![];
    let mut computed = vec![];
    let mut drivers = vec![];
    for it in &plan.items {
        let (order, src) = docs.get(it.id.as_str()).copied().unwrap_or((0, &Value::Null));
        let cal = &plan.calendars[&it.calendar];
        let day = cal.minutes_per_day.max(1) as f64;
        let mut level = 1;
        let mut cur = it.id.as_str();
        while let Some(p) = parent.get(cur) {
            level += 1;
            cur = p;
            if level > 64 {
                break;
            }
        }
        let summary = it.kind == Kind::Summary;
        let kind = match it.kind {
            Kind::Task => "task",
            Kind::Milestone => "milestone",
            Kind::Summary => "summary",
        };
        items.push(vec![
            s(&it.id), text(&src["name"]), s(kind), it.parent.as_deref().map_or(Sql::Null, s), Sql::Integer(level),
            Sql::Integer(order as i64), if summary { Sql::Null } else { Sql::Integer(it.duration) },
            if summary { Sql::Null } else { real(it.duration as f64 / day) }, s(&it.calendar),
            s(it.constraint.as_str()), opt_t(it.constraint_at), opt_t(it.deadline), opt_t(it.actual_start),
            opt_t(it.actual_finish), Sql::Integer(it.percent), text(&src["class"]),
        ]);
        let Some((start, finish)) = sch.dates(&it.id) else { continue };
        let node = sch.nodes.get(&it.id);
        let (dk, dfrom, dtype) = match node.map(|n| &n.driver) {
            None => (Sql::Null, Sql::Null, Sql::Null),
            Some(Driver::ProjectStart) => (s("project_start"), Sql::Null, Sql::Null),
            Some(Driver::StatusDate) => (s("status_date"), Sql::Null, Sql::Null),
            Some(Driver::Actual) => (s("actual"), Sql::Null, Sql::Null),
            Some(Driver::Leveling) => (s("leveling"), Sql::Null, Sql::Null),
            Some(Driver::Constraint(c)) => (s("constraint"), Sql::Null, s(c.as_str())),
            Some(Driver::Link(i)) => {
                let l = &plan.links[*i];
                (s("link"), s(&l.from), s(l.kind.as_str()))
            }
        };
        let dtext = node.map_or(Sql::Null, |n| s(&driver_text(sch, &n.driver)));
        if node.is_some() {
            drivers.push(vec![s(&it.id), dk.clone(), dfrom.clone(), dtype.clone(), dtext.clone()]);
        }
        let c = sch.costs.get(&it.id);
        let bl = plan.baseline.as_ref().and_then(|b| b.items.get(&it.id)).copied();
        computed.push(vec![
            s(&it.id), t(start), t(finish), node.map_or(Sql::Null, |n| t(n.ls)), node.map_or(Sql::Null, |n| t(n.lf)),
            node.map_or(Sql::Null, |n| Sql::Integer(n.total)), node.map_or(Sql::Null, |n| real(n.total as f64 / day)),
            node.map_or(Sql::Null, |n| Sql::Integer(n.free)), Sql::Integer(critical.contains(it.id.as_str()) as i64),
            dk, dfrom, dtype, dtext,
            c.map_or(Sql::Null, |c| money(c.cost)), c.map_or(Sql::Null, |c| money(c.actual)),
            c.filter(|c| c.work > 0).map_or(Sql::Null, |c| real(c.work as f64 / 60.0)),
            bl.map_or(Sql::Null, |b| t(b.0)), bl.map_or(Sql::Null, |b| t(b.1)),
            bl.map_or(Sql::Null, |b| real(cal.work_between(b.0, start) as f64 / day)),
            bl.map_or(Sql::Null, |b| real(cal.work_between(b.1, finish) as f64 / day)),
        ]);
    }
    insert(&conn, "items", items).map_err(e)?;
    insert(&conn, "computed", computed).map_err(e)?;
    insert(&conn, "drivers", drivers).map_err(e)?;

    let links = doc["links"].as_array().into_iter().flatten()
        .map(|l| vec![text(&l["from"]), text(&l["to"]), s(l["type"].as_str().unwrap_or("FS")), text(&l["lag"])]);
    insert(&conn, "links", links).map_err(e)?;

    // Cost per resource: sum of its assignments (a summary task lists only its own).
    let mut per: BTreeMap<&str, i64> = BTreeMap::new();
    for c in sch.costs.iter().filter(|(k, _)| !k.is_empty()).map(|(_, c)| c) {
        for a in &c.assignments {
            *per.entry(a.resource.as_str()).or_default() += a.cost;
        }
    }
    let resources = plan.resources.iter().map(|r| {
        let l = sch.loads.get(&r.id);
        vec![
            s(&r.id), s(&r.name),
            s(match r.rtype { ResourceType::Work => "work", ResourceType::Material => "material", ResourceType::Cost => "cost" }),
            s(if r.external { "external" } else { "internal" }), real(r.max_units as f64 / 1000.0),
            r.calendar.as_deref().map_or(Sql::Null, s), l.map_or(real(0.0), |l| real(l.work as f64 / 60.0)),
            money(*per.get(r.id.as_str()).unwrap_or(&0)), l.map_or(Sql::Integer(0), |l| Sql::Integer(l.peak)),
            Sql::Integer(l.map_or(0, |l| l.over_days.len() as i64)),
        ]
    });
    insert(&conn, "resources", resources).map_err(e)?;
    let assignments = plan.assignments.iter().map(|a| {
        let r = plan.resources.iter().find(|r| r.id == a.resource);
        let calc = sch.costs.get(&a.task).and_then(|c| c.assignments.iter().find(|x| x.resource == a.resource));
        let units = match r.map(|r| r.rtype) {
            Some(ResourceType::Work) => real(a.units as f64 / 1000.0),
            Some(ResourceType::Material) => real(a.quantity as f64 / 1000.0),
            _ => Sql::Null,
        };
        vec![s(&a.task), s(&a.resource), units, calc.map_or(Sql::Null, |x| real(x.work as f64 / 60.0)), calc.map_or(Sql::Null, |x| money(x.cost))]
    });
    insert(&conn, "assignments", assignments).map_err(e)?;

    let path = sch.critical.iter().enumerate().map(|(k, id)| {
        let it = plan.items.iter().find(|i| &i.id == id).unwrap();
        let n = &sch.nodes[id];
        let day = plan.calendars[&it.calendar].minutes_per_day.max(1) as f64;
        let name = docs.get(id.as_str()).map_or(Sql::Null, |d| text(&d.1["name"]));
        vec![Sql::Integer(k as i64 + 1), s(id), name, s(if it.kind == Kind::Milestone { "milestone" } else { "task" }),
            t(n.es), t(n.ef), real(n.total as f64 / day)]
    });
    insert(&conn, "critical_path", path).map_err(e)?;

    let low = sql.to_lowercase();
    let (want_down, want_up) = (low.contains("downstream"), low.contains("upstream"));
    if want_down || want_up {
        let (ids, pairs, note) = closure(sch, sql, CLOSURE_CAP);
        notes.extend(note);
        if want_down {
            let mut rows: Vec<&(usize, usize, i64)> = pairs.iter().collect();
            rows.sort_unstable_by_key(|p| (p.0, p.1));
            insert(&conn, "downstream", rows.into_iter().map(|p| vec![s(&ids[p.0]), s(&ids[p.1]), Sql::Integer(p.2)])).map_err(e)?;
        }
        if want_up {
            let mut rows: Vec<&(usize, usize, i64)> = pairs.iter().collect();
            rows.sort_unstable_by_key(|p| (p.1, p.0));
            insert(&conn, "upstream", rows.into_iter().map(|p| vec![s(&ids[p.1]), s(&ids[p.0]), Sql::Integer(p.2)])).map_err(e)?;
        }
    }

    if let Some(b) = before {
        let ev = hitos_core::events::detect(b, doc)
            .map_err(|d| d.iter().map(|x| format!("{} [{}] {} {}", crate::severity(x.severity), x.code, x.path, diag_text(x))).collect::<Vec<_>>().join("\n"))?;
        let rows = ev.iter().map(|x| {
            let d = &x["data"];
            let side = |k: &str| match &d[k] {
                Value::Null => Sql::Null,
                Value::String(v) => s(v),
                v => s(&v.to_string()),
            };
            vec![text(&x["type"]), text(&x["subject"]), d["deltaDays"].as_f64().map_or(Sql::Null, real), side("before"), side("after"), s(&x.to_string())]
        });
        insert(&conn, "events", rows).map_err(e)?;
    }
    if let Some((id, delay)) = impact {
        insert(&conn, "impact", impact_rows(sch, id, delay)?).map_err(e)?;
    }
    conn.execute_batch("COMMIT; PRAGMA query_only = ON;").map_err(e)?;
    Ok(Db { conn, notes })
}

/// impact(id, delay): lengthens the task in the engine, recalculates and returns the items that change.
fn impact_rows(base: &Schedule, id: &str, delay: &str) -> Result<Vec<Vec<Sql>>, String> {
    let Some(it) = base.plan.items.iter().find(|i| i.id == id && i.duration > 0) else {
        return Err(format!("--impacto: {}", tx!("cli.main.not_task_with_duration", id = id)));
    };
    let cal = &base.plan.calendars[&it.calendar];
    let extra = parse_duration(delay, cal.minutes_per_day).ok_or_else(|| format!("--impacto: {}", tx!("cli.main.invalid_delay", delay = delay)))?;
    let mut plan = base.plan.clone();
    plan.items.iter_mut().find(|i| i.id == id).unwrap().duration += extra;
    let changed = schedule(plan, Options::default())
        .map_err(|d| d.iter().map(diag_text).collect::<Vec<_>>().join("\n"))?;
    let mut rows = vec![];
    for (k, n) in &changed.nodes {
        let o = &base.nodes[k];
        if (n.es, n.ef, n.total) == (o.es, o.ef, o.total) {
            continue;
        }
        let c = &base.plan.calendars[&base.plan.items.iter().find(|i| &i.id == k).unwrap().calendar];
        let day = c.minutes_per_day.max(1) as f64;
        rows.push(vec![s(k), t(o.es), t(n.es), t(o.ef), t(n.ef), real(o.total as f64 / day), real(n.total as f64 / day),
            real(c.work_between(o.ef, n.ef) as f64 / day)]);
    }
    Ok(rows)
}

/// Single-quoted strings in the query: the IDs it quotes.
fn literals(sql: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut it = sql.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\'' {
            continue;
        }
        let mut cur = String::new();
        while let Some(c) = it.next() {
            if c == '\'' {
                if it.peek() == Some(&'\'') {
                    it.next();
                    cur.push('\'');
                    continue;
                }
                break;
            }
            cur.push(c);
        }
        out.insert(cur);
    }
    out
}

/// Transitive closure (from, to, minimum distance) over the links that move dates
/// (summary links already expanded to their tasks; without informational ones). If it exceeds `cap` rows,
/// only those touching some ID quoted in the query are computed.
pub fn closure(sch: &Schedule, sql: &str, cap: usize) -> (Vec<String>, Vec<(usize, usize, i64)>, Option<String>) {
    let ids: Vec<String> = sch.nodes.keys().cloned().collect();
    let pos: BTreeMap<&str, usize> = ids.iter().enumerate().map(|(k, id)| (id.as_str(), k)).collect();
    let n = ids.len();
    let mut fwd: Vec<Vec<usize>> = vec![vec![]; n];
    let mut back: Vec<Vec<usize>> = vec![vec![]; n];
    for l in sch.plan.links.iter().filter(|l| !l.info) {
        if let (Some(&a), Some(&b)) = (pos.get(l.from.as_str()), pos.get(l.to.as_str())) {
            fwd[a].push(b);
            back[b].push(a);
        }
    }
    for v in fwd.iter_mut().chain(back.iter_mut()) {
        v.sort_unstable();
        v.dedup();
    }
    let mut seen = vec![usize::MAX; n];
    let mut stamp = 0;
    let mut bfs = |adj: &[Vec<usize>], src: usize, out: &mut dyn FnMut(usize, i64)| {
        stamp += 1;
        seen[src] = stamp;
        let mut frontier = vec![src];
        let mut dist = 0;
        while !frontier.is_empty() {
            dist += 1;
            let mut next = vec![];
            for &x in &frontier {
                for &y in &adj[x] {
                    if seen[y] != stamp {
                        seen[y] = stamp;
                        out(y, dist);
                        next.push(y);
                    }
                }
            }
            frontier = next;
        }
    };
    let mut pairs = vec![];
    let mut full = true;
    for src in 0..n {
        bfs(&fwd, src, &mut |y, d| pairs.push((src, y, d)));
        if pairs.len() > cap {
            full = false;
            break;
        }
    }
    if full {
        return (ids, pairs, None);
    }
    let cited: Vec<usize> = literals(sql).iter().filter_map(|x| pos.get(x.as_str()).copied()).collect();
    let mut set: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for &c in &cited {
        bfs(&fwd, c, &mut |y, d| {
            set.insert((c, y), d);
        });
        bfs(&back, c, &mut |y, d| {
            set.insert((y, c), d);
        });
    }
    let list: Vec<String> = cited.iter().map(|&c| ids[c].clone()).collect();
    let note = if list.is_empty() {
        tx!("cli.query.closure_empty", cap = cap)
    } else {
        tx!("cli.query.closure_limited", cap = cap, ids = list.join(", "))
    };
    (ids, set.into_iter().map(|((a, b), d)| (a, b, d)).collect(), Some(note))
}

/// First word of the query, without spaces or comments.
fn first_keyword(sql: &str) -> String {
    let mut rest = sql;
    loop {
        rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix("--") {
            rest = r.split_once('\n').map_or("", |x| x.1);
        } else if let Some(r) = rest.strip_prefix("/*") {
            rest = r.split_once("*/").map_or("", |x| x.1);
        } else {
            break;
        }
    }
    rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase()
}

/// Query for the MCP `query` tool: schedules the plan, runs one read statement and returns
/// columns and up to 500 rows. Never exits the program: errors come back as text.
pub fn query_json(doc: &Value, sql: &str) -> Result<Value, String> {
    let (plan, d) = hitos_core::parse_plan(&hitos_core::reference::calculable(doc));
    let err = |d: &[hitos_core::Diagnostic]| d.iter().filter(|x| x.severity == "error").map(|x| tr(&x.msg)).collect::<Vec<_>>().join("; ");
    let plan = plan.ok_or_else(|| err(&d))?;
    let s = schedule(plan, Options::default()).map_err(|d| err(&d))?;
    let db = build(doc, &s, None, None, sql)?;
    let (cols, mut rows) = query(&db.conn, sql)?;
    let total = rows.len();
    rows.truncate(500);
    let rows: Vec<Value> = serde_json::from_str::<Value>(&to_json(&cols, &rows)).map_err(|e| e.to_string())?.as_array().cloned().unwrap_or_default();
    Ok(json!({"columns": cols, "rows": rows, "total": total, "truncated": total > 500}))
}

/// Runs a single read statement and returns columns and rows.
pub fn query(conn: &Connection, sql: &str) -> Result<(Vec<String>, Vec<Vec<Sql>>), String> {
    if !matches!(first_keyword(sql).as_str(), "select" | "with" | "values") {
        return Err(tx!("cli.query.read_only"));
    }
    let mut st = conn.prepare(sql).map_err(|e| match e {
        rusqlite::Error::MultipleStatement => tx!("cli.query.one_statement"),
        e => tx!("cli.query.invalid", error = e),
    })?;
    if !st.readonly() {
        return Err(tx!("cli.query.would_modify"));
    }
    let cols: Vec<String> = st.column_names().into_iter().map(String::from).collect();
    let mut out = vec![];
    let mut rows = st.query([]).map_err(|e| tx!("cli.query.invalid", error = e))?;
    while let Some(r) = rows.next().map_err(|e| tx!("cli.query.failed", error = e))? {
        out.push((0..cols.len()).map(|i| r.get::<_, Sql>(i).unwrap_or(Sql::Null)).collect());
    }
    Ok((cols, out))
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let s = format!("{x:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn cell(v: &Sql) -> String {
    match v {
        Sql::Null => String::new(),
        Sql::Integer(i) => i.to_string(),
        Sql::Real(x) => num(*x),
        Sql::Text(s) => s.clone(),
        Sql::Blob(b) => format!("<{} bytes>", b.len()),
    }
}

fn json_value(v: &Sql) -> Value {
    match v {
        Sql::Null => Value::Null,
        Sql::Integer(i) => json!(i),
        Sql::Real(x) => json!(x),
        Sql::Text(s) => json!(s),
        Sql::Blob(b) => json!(format!("<{} bytes>", b.len())),
    }
}

pub fn to_json(cols: &[String], rows: &[Vec<Sql>]) -> String {
    let list: Vec<Value> = rows.iter()
        .map(|r| Value::Object(cols.iter().zip(r).map(|(c, v)| (c.clone(), json_value(v))).collect::<Map<_, _>>()))
        .collect();
    serde_json::to_string_pretty(&list).unwrap()
}

pub fn to_csv(cols: &[String], rows: &[Vec<Sql>]) -> String {
    let q = |x: &str| if x.contains([',', '"', '\n', '\r']) { format!("\"{}\"", x.replace('"', "\"\"")) } else { x.to_string() };
    let mut out = cols.iter().map(|c| q(c)).collect::<Vec<_>>().join(",") + "\n";
    for r in rows {
        let line: Vec<String> = r.iter().map(|v| match v {
            Sql::Real(x) => x.to_string(),
            v => q(&cell(v)),
        }).collect();
        out += &(line.join(",") + "\n");
    }
    out
}

/// Aligned table; long cells are truncated with "…".
pub fn to_text(cols: &[String], rows: &[Vec<Sql>]) -> String {
    const MAX: usize = 40;
    let cut = |x: String| {
        let x = x.replace(['\n', '\r'], " ");
        if x.chars().count() > MAX { x.chars().take(MAX - 1).collect::<String>() + "…" } else { x }
    };
    let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|v| cut(cell(v))).collect()).collect();
    let mut width: Vec<usize> = cols.iter().map(|c| c.chars().count()).collect();
    for r in &cells {
        for (w, c) in width.iter_mut().zip(r) {
            *w = (*w).max(c.chars().count());
        }
    }
    let numeric: Vec<bool> = (0..cols.len())
        .map(|k| rows.iter().any(|r| matches!(r[k], Sql::Integer(_) | Sql::Real(_))) && rows.iter().all(|r| !matches!(r[k], Sql::Text(_))))
        .collect();
    let pad = |x: &str, w: usize, right: bool| {
        let fill = " ".repeat(w - x.chars().count());
        if right { fill + x } else { x.to_string() + &fill }
    };
    let line = |r: &[String]| r.iter().enumerate().map(|(k, c)| pad(c, width[k], numeric[k])).collect::<Vec<_>>().join("  ").trim_end().to_string();
    let mut out = line(cols) + "\n";
    out += &(width.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>().join("  ") + "\n");
    for r in &cells {
        out += &(line(r) + "\n");
    }
    out += &format!("({})\n", if rows.len() == 1 { tx!("cli.query.one_row") } else { tx!("cli.query.n_rows", n = rows.len()) });
    out
}

fn print_tables(conn: &Connection) {
    for (name, desc, _) in TABLES {
        let mut st = conn.prepare(&format!("PRAGMA table_info({name})")).unwrap();
        let cols: Vec<String> = st.query_map([], |r| Ok(format!("{} {}", r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
            .unwrap().filter_map(Result::ok).collect();
        println!("{name}: {}\n    {}\n", tr(&Msg::new(desc)), cols.join(", "));
    }
    println!("{}", tx!("cli.query.example"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conformance(name: &str) -> Value {
        let text = std::fs::read_to_string(format!("{}/../../conformance/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["input"].clone()
    }

    /// Own example plan, with a baseline and a status date.
    fn muestra() -> Value {
        let text = std::fs::read_to_string(format!("{}/../../examples/reforma-oficina.hitos", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut doc: Value = serde_json::from_str(&text).unwrap();
        doc["project"]["statusDate"] = json!("2027-02-01T08:00");
        hitos_core::baseline::capture(&doc, "BL0", Some("Contract"), None).unwrap()
    }

    fn db(doc: &Value, sql: &str) -> Db {
        let (s, _) = run(doc);
        build(doc, &s, None, None, sql).unwrap()
    }

    fn one(d: &Db, sql: &str) -> Vec<Sql> {
        let (_, rows) = query(&d.conn, sql).unwrap();
        assert_eq!(rows.len(), 1, "{sql}");
        rows.into_iter().next().unwrap()
    }

    #[test]
    fn costos_del_proyecto_tareas_y_recursos() {
        let d = db(&conformance("recursos-costos.json"), "");
        assert_eq!(one(&d, "SELECT cost, currency FROM project"), vec![Sql::Real(4345.0), s("EUR")]);
        assert_eq!(one(&d, "SELECT cost FROM computed WHERE item_id = 'B'"), vec![Sql::Real(3545.0)]);
        assert_eq!(one(&d, "SELECT start, finish, critical FROM computed WHERE item_id = 'B'"),
            vec![s("2027-01-06T08:00"), s("2027-01-08T17:00"), Sql::Integer(1)]);
        // Ana: 16 h on A and 12 h on B.
        assert_eq!(one(&d, "SELECT work_hours, cost FROM resources WHERE id = 'ana'"), vec![Sql::Real(28.0), Sql::Real(1400.0)]);
        assert_eq!(one(&d, "SELECT units, cost FROM assignments WHERE task_id = 'B' AND resource_id = 'hormigon'"), vec![Sql::Real(12.5), Sql::Real(125.0)]);
        assert_eq!(one(&d, "SELECT group_concat(id, ' ') FROM (SELECT id FROM critical_path ORDER BY seq)"), vec![s("A B")]);
        assert_eq!(one(&d, "SELECT kind, from_id, type FROM drivers WHERE item_id = 'B'"), vec![s("link"), s("A"), s("FS")]);
    }

    #[test]
    fn cierre_transitivo_en_la_muestra() {
        let d = db(&muestra(), "downstream upstream");
        assert_eq!(one(&d, "SELECT distance FROM downstream WHERE item_id = 'B1' AND descendant_id = 'B2'"), vec![Sql::Integer(1)]);
        assert_eq!(one(&d, "SELECT distance FROM upstream WHERE item_id = 'B2' AND ancestor_id = 'B1'"), vec![Sql::Integer(1)]);
        // Everything downstream of B1 is also downstream of its predecessor.
        let (_, rows) = query(&d.conn, "SELECT descendant_id FROM downstream WHERE item_id = 'B1'
            EXCEPT SELECT descendant_id FROM downstream WHERE item_id = (SELECT ancestor_id FROM upstream WHERE item_id = 'B1' AND distance = 1 LIMIT 1)").unwrap();
        assert!(rows.is_empty());
        assert_eq!(one(&d, "SELECT count(*) FROM downstream d JOIN upstream u ON u.item_id = d.descendant_id AND u.ancestor_id = d.item_id"),
            one(&d, "SELECT count(*) FROM downstream"));
    }

    #[test]
    fn la_muestra_tiene_linea_base_y_fecha_de_estado() {
        let d = db(&muestra(), "");
        assert_eq!(one(&d, "SELECT status_date IS NOT NULL, baseline_finish IS NOT NULL FROM project"), vec![Sql::Integer(1), Sql::Integer(1)]);
        assert_eq!(one(&d, "SELECT type, level FROM items WHERE id = 'M1'"), vec![s("milestone"), Sql::Integer(2)]);
        let (_, rows) = query(&d.conn, "SELECT * FROM critical_path").unwrap();
        assert!(!rows.is_empty());
    }

    #[test]
    fn solo_lectura() {
        let d = db(&conformance("recursos-costos.json"), "");
        for bad in ["DELETE FROM items", "UPDATE project SET cost = 0", "DROP TABLE items", "PRAGMA query_only = OFF",
            "ATTACH 'x.db' AS x", "WITH a AS (SELECT 1) DELETE FROM items", "SELECT 1; DELETE FROM items", "CREATE TABLE t(x)"] {
            assert!(query(&d.conn, bad).is_err(), "{bad}");
        }
        assert_eq!(one(&d, "SELECT count(*) FROM items"), vec![Sql::Integer(2)]);
        assert!(query(&d.conn, "-- comentario\nSELECT 1").is_ok());
    }

    #[test]
    fn cierre_limitado_a_los_ids_citados() {
        let doc = muestra();
        let (sch, _) = run(&doc);
        let (ids, pairs, note) = closure(&sch, "SELECT * FROM downstream WHERE item_id = 'B1'", 1);
        assert!(note.is_some());
        assert!(pairs.iter().any(|p| ids[p.0] == "B1" && ids[p.1] == "B2"));
        assert!(pairs.iter().all(|p| ids[p.0] == "B1" || ids[p.1] == "B1"));
    }

    #[test]
    fn impacto_con_el_motor() {
        let doc = conformance("recursos-costos.json");
        let (sch, _) = run(&doc);
        let d = build(&doc, &sch, None, Some(("A", "P2D")), "").unwrap();
        assert_eq!(one(&d, "SELECT finish_after, finish_delta_days FROM impact WHERE item_id = 'B'"), vec![s("2027-01-12T17:00"), Sql::Real(2.0)]);
    }

    #[test]
    fn formatos() {
        let cols = vec!["id".to_string(), "x".to_string()];
        let rows = vec![vec![s("a,b"), Sql::Real(2.5)], vec![s("c"), Sql::Null]];
        assert_eq!(to_csv(&cols, &rows), "id,x\n\"a,b\",2.5\nc,\n");
        assert!(to_json(&cols, &rows).contains("\"x\": null"));
        assert_eq!(to_text(&cols, &rows), "id     x\n---  ---\na,b  2.5\nc\n(2 rows)\n");
    }
}
