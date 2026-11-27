// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Resource matching: decides whether "Tomi" arriving in an import is "Tomás Pérez" from the shared pool.
//! Only an identical email or code matches on its own; everything else is a suggestion a person decides,
//! because a mistake here mixes the load of two people.

use crate::i18n::{Lang, Msg};
use crate::msg;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Lowercase and without accents: "Tomás Muñoz" → "tomas munoz".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        out.push(match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            'ý' | 'ÿ' => 'y',
            'ß' => 's',
            c => c,
        });
    }
    out
}

/// Comparable name: without accents or capitals; dots disappear ("S.L." → "sl") and the rest
/// of the punctuation separates words.
pub fn normalize(s: &str) -> String {
    let f: String = fold(s).chars().filter(|c| *c != '.').map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    f.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Legal forms that do not distinguish one company from another.
const COMPANY: [&str; 22] = [
    "sl", "sa", "slu", "sau", "sll", "slne", "sc", "cb", "scp", "srl", "sas", "gmbh", "ag", "kg", "ltd", "ltda", "llc", "inc", "corp", "plc", "bv", "nv",
];

fn tokens(s: &str) -> Vec<String> {
    normalize(s).split(' ').filter(|t| !t.is_empty()).map(String::from).collect()
}

fn without_company(t: &[String]) -> Vec<String> {
    let v: Vec<String> = t.iter().filter(|x| !COMPANY.contains(&x.as_str()) && x.as_str() != "y" && x.as_str() != "cia").cloned().collect();
    if v.is_empty() { t.to_vec() } else { v }
}

/// Resource id from the name: "Tomás Pérez" → "R-tomas-perez". `taken` says which ids already exist.
pub fn resource_id(name: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let base = format!("R-{}", tokens(name).join("-"));
    let base = if base == "R-" { "R-recurso".to_string() } else { base };
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|c| !taken(c)).unwrap()
}

/// Common Spanish diminutives and nicknames → first name (without accents).
const NICKNAMES: [(&str, &[&str]); 52] = [
    ("tomi", &["tomas"]), ("tomy", &["tomas"]), ("tommy", &["tomas"]),
    ("pepe", &["jose"]), ("pepito", &["jose"]), ("pepa", &["josefa"]), ("chema", &["jose maria"]), ("josema", &["jose maria"]),
    ("paco", &["francisco"]), ("paquito", &["francisco"]), ("pancho", &["francisco"]), ("curro", &["francisco"]), ("fran", &["francisco"]),
    ("paqui", &["francisca"]), ("nacho", &["ignacio"]), ("lola", &["dolores"]), ("loli", &["dolores"]),
    ("manolo", &["manuel"]), ("manu", &["manuel"]), ("lolo", &["manuel"]), ("tono", &["antonio"]), ("toni", &["antonio"]), ("tony", &["antonio"]),
    ("quique", &["enrique"]), ("kike", &["enrique"]), ("concha", &["concepcion"]), ("conchi", &["concepcion"]), ("conchita", &["concepcion"]),
    ("charo", &["rosario"]), ("chari", &["rosario"]), ("tere", &["teresa"]), ("maite", &["maria teresa"]), ("memo", &["guillermo"]),
    ("beto", &["alberto", "roberto"]), ("lupe", &["guadalupe"]), ("pili", &["pilar"]), ("rafa", &["rafael"]), ("javi", &["javier"]),
    ("dani", &["daniel", "daniela"]), ("alex", &["alejandro", "alejandra"]), ("edu", &["eduardo"]), ("nando", &["fernando"]),
    ("isa", &["isabel"]), ("santi", &["santiago"]), ("nico", &["nicolas"]), ("chus", &["jesus"]), ("chucho", &["jesus"]),
    ("chelo", &["consuelo"]), ("lucho", &["luis"]), ("juanjo", &["juan jose"]), ("juanma", &["juan manuel"]), ("vero", &["veronica"]),
];

fn nickname(t: &str) -> Option<&'static [&'static str]> {
    NICKNAMES.iter().find(|(k, _)| *k == t).map(|(_, v)| *v)
}

/// Jaro-Winkler similarity between 0 and 1.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return if a == b { 1.0 } else { 0.0 };
    }
    let window = (a.len().max(b.len()) / 2).saturating_sub(1);
    let (mut ma, mut mb) = (vec![false; a.len()], vec![false; b.len()]);
    let mut matches = 0usize;
    for i in 0..a.len() {
        let (lo, hi) = (i.saturating_sub(window), (i + window + 1).min(b.len()));
        for j in lo..hi {
            if !mb[j] && a[i] == b[j] {
                ma[i] = true;
                mb[j] = true;
                matches += 1;
                break;
            }
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let (mut k, mut trans) = (0, 0);
    for i in 0..a.len() {
        if ma[i] {
            while !mb[k] {
                k += 1;
            }
            if a[i] != b[k] {
                trans += 1;
            }
            k += 1;
        }
    }
    let m = matches as f64;
    let jaro = (m / a.len() as f64 + m / b.len() as f64 + (m - trans as f64 / 2.0) / m) / 3.0;
    let prefix = a.iter().zip(&b).take(4).take_while(|(x, y)| x == y).count() as f64;
    jaro + prefix * 0.1 * (1.0 - jaro)
}

/// Word similarity: each word of the short list with its best match in the long one.
fn token_similarity(a: &[String], b: &[String]) -> f64 {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short.is_empty() {
        return 0.0;
    }
    let sum: f64 = short.iter().map(|x| long.iter().map(|y| jaro_winkler(x, y)).fold(0.0, f64::max)).sum();
    // Extra words in the long list subtract a little: "Ana" is not equal to "Ana Gil Ruiz".
    sum / short.len() as f64 * (1.0 - 0.05 * (long.len() - short.len()) as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub score: u8,
    pub reason: Msg,
}

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub id: String,
    pub name: String,
    /// Candidates from best to worst; the first is the suggestion.
    pub candidates: Vec<Candidate>,
    /// Same email or code: matched without asking.
    pub automatic: bool,
}

impl Suggestion {
    pub fn best(&self) -> Option<&Candidate> {
        self.candidates.first()
    }
}

fn field<'a>(r: &'a Value, k: &str) -> Option<&'a str> {
    r.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

/// Whether `rest` (incoming surnames) fits `pool_rest`: all appear, with high similarity.
fn rest_matches(rest: &[String], pool_rest: &[String]) -> bool {
    !rest.is_empty() && rest.iter().all(|t| pool_rest.iter().any(|p| p == t || jaro_winkler(p, t) >= 0.92))
}

/// Score of an incoming resource against one from the pool, with the reason.
pub fn score(incoming: &Value, pool: &Value) -> Option<(u8, Msg)> {
    let low = |r: &Value, k: &str| field(r, k).map(fold);
    if let (Some(a), Some(b)) = (low(incoming, "email"), low(pool, "email")) {
        if a == b {
            return Some((100, msg!("match.same_email", value = a)));
        }
    }
    if let (Some(a), Some(b)) = (low(incoming, "code"), low(pool, "code")) {
        if a == b {
            return Some((100, msg!("match.same_code", value = a)));
        }
    }
    let name = field(incoming, "name").or(field(incoming, "id")).unwrap_or("");
    let pname = field(pool, "name").unwrap_or("");
    let (ti, tp) = (tokens(name), tokens(pname));
    if ti.is_empty() || tp.is_empty() {
        return None;
    }
    if ti == tp {
        return Some((95, msg!("match.same_name")));
    }
    for a in pool.get("aliases").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if tokens(a) == ti {
            return Some((95, msg!("match.learned_alias", value = a)));
        }
    }
    let (ci, cp) = (without_company(&ti), without_company(&tp));
    if ci == cp {
        return Some((93, msg!("match.same_name_no_legal_form")));
    }
    // Words as they were written, so the reason reads well: "Tomi es diminutivo de Tomás".
    let (wi, wp): (Vec<&str>, Vec<&str>) = (name.split_whitespace().collect(), pname.split_whitespace().collect());
    let shown = |w: &[&str], n: usize, fallback: &str| if w.len() >= n { w[..n].join(" ") } else { fallback.to_string() };
    let mut best: Option<(u8, Msg)> = None;
    let mut take = |s: u8, why: Msg| {
        if best.as_ref().is_none_or(|b| s > b.0) {
            best = Some((s, why));
        }
    };
    // Diminutive or nickname of the first name: Tomi → Tomás, Chema → José María.
    if let Some(canon) = nickname(&ti[0]) {
        for c in canon {
            let ct: Vec<String> = c.split(' ').map(String::from).collect();
            if tp.len() >= ct.len() && tp[..ct.len()] == ct[..] {
                let (rest, prest) = (&ti[1..], &tp[ct.len()..]);
                let (a, b) = (shown(&wi, 1, &ti[0]), shown(&wp, ct.len(), c));
                if rest.is_empty() {
                    take(85, msg!("match.nickname", a = a, b = b));
                } else if rest_matches(rest, prest) {
                    take(92, msg!("match.nickname_surnames", a = a, b = b));
                }
            }
        }
    }
    // Initial and surnames: "J. García" → "José García".
    if ti[0].chars().count() == 1 && tp[0].starts_with(ti[0].as_str()) && rest_matches(&ti[1..], &tp[1..]) {
        take(80, msg!("match.initial_surnames"));
    }
    // Start of the first name: "Tom" → "Tomás", "Ana" → "Ana María".
    if ti[0].chars().count() >= 3 && tp[0].starts_with(ti[0].as_str()) && ti[0] != tp[0] {
        let rest = &ti[1..];
        let (a, b) = (shown(&wi, 1, &ti[0]), shown(&wp, 1, &tp[0]));
        if rest.is_empty() {
            take(75, msg!("match.prefix", a = a, b = b));
        } else if rest_matches(rest, &tp[1..]) {
            take(88, msg!("match.prefix_surnames", a = a, b = b));
        }
    }
    // Only the first name, equal: "Tomás" → "Tomás Pérez".
    if ti.len() == 1 && tp.len() > 1 && ti[0] == tp[0] {
        take(80, msg!("match.same_first_name"));
    }
    // With an initial, letter similarity would randomly favor one of the names starting the same.
    if ti[0].chars().count() == 1 {
        return best;
    }
    let full = jaro_winkler(&ci.join(" "), &cp.join(" "));
    let by_tokens = token_similarity(&ci, &cp);
    let sim = full.max(by_tokens);
    if sim >= 0.8 {
        // Letter similarity never beats an explicit rule.
        take(((sim * 100.0).round() as u8).min(90), msg!("match.similar_name", percent = format!("{:.0}", sim * 100.0)));
    }
    best
}

/// Suggestions for an incoming resource against the pool.
pub fn suggest(incoming: &Value, pool: &[Value]) -> Suggestion {
    let mut candidates: Vec<Candidate> = pool
        .iter()
        .filter_map(|p| {
            let (s, why) = score(incoming, p)?;
            (s >= 50).then(|| Candidate {
                id: field(p, "id").unwrap_or("").to_string(),
                name: field(p, "name").unwrap_or("").to_string(),
                score: s,
                reason: why,
            })
        })
        .collect();
    candidates.sort_by(|a, b| b.score.cmp(&a.score).then(a.name.cmp(&b.name)));
    candidates.truncate(5);
    // Two with the same email or code is not automatic: someone has to decide.
    let automatic = candidates.first().is_some_and(|c| c.score == 100) && candidates.get(1).is_none_or(|c| c.score < 100);
    Suggestion {
        id: field(incoming, "id").unwrap_or("").to_string(),
        name: field(incoming, "name").or(field(incoming, "id")).unwrap_or("").to_string(),
        candidates,
        automatic,
    }
}

pub fn suggest_all(incoming: &[Value], pool: &[Value]) -> Vec<Suggestion> {
    incoming.iter().map(|r| suggest(r, pool)).collect()
}

/// What a person (or the map) decides for a plan resource.
#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    /// It is this pool resource.
    Same(String),
    /// It is new: added to the pool.
    New,
    /// Left as is, outside the pool.
    Ignore,
}

impl Decision {
    pub fn parse(s: &str) -> Option<Decision> {
        match s.trim() {
            "" => None,
            "nuevo" | "new" | "neu" => Some(Decision::New),
            "ignorar" | "ignore" | "ignorieren" => Some(Decision::Ignore),
            id => Some(Decision::Same(id.to_string())),
        }
    }

    pub fn as_text(&self) -> String {
        match self {
            Decision::Same(id) => id.clone(),
            Decision::New => "nuevo".into(),
            Decision::Ignore => "ignorar".into(),
        }
    }
}

/// Empty pool.
pub fn new_pool() -> Value {
    json!({"hitosPool": "0.1", "resources": []})
}

pub fn pool_resources(pool: &Value) -> Vec<Value> {
    pool.get("resources").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Editable map with the suggestions. Only automatic ones carry a decision; a person completes the rest.
/// `lang` is the language of the reasons and the map's help.
pub fn proposal(suggestions: &[Suggestion], lang: Lang) -> Value {
    let list: Vec<Value> = suggestions
        .iter()
        .map(|s| {
            let cands: Vec<Value> =
                s.candidates.iter().map(|c| json!({"id": c.id, "name": c.name, "score": c.score, "reason": c.reason.render(lang)})).collect();
            json!({"resource": s.id, "name": s.name,
                "decision": if s.automatic { s.best().map_or(String::new(), |c| c.id.clone()) } else { String::new() },
                "suggestion": s.best().map(|c| c.id.clone()), "score": s.best().map(|c| c.score), "candidates": cands})
        })
        .collect();
    json!({"hitosResourceMap": "0.1",
        "help": crate::i18n::t(lang, "match.map_help"),
        "resources": list})
}

/// Reads the decisions of a map. Returns an error if any is missing or invalid.
pub fn read_map(map: &Value) -> Result<Vec<(String, Decision)>, Msg> {
    let list = map.get("resources").and_then(Value::as_array).ok_or_else(|| msg!("match.map_no_list"))?;
    let mut out = vec![];
    let mut pending = vec![];
    for e in list {
        let Some(id) = e.get("resource").and_then(Value::as_str) else { return Err(msg!("match.map_entry_no_resource")) };
        match e.get("decision").and_then(Value::as_str).and_then(Decision::parse) {
            Some(d) => out.push((id.to_string(), d)),
            None => pending.push(id.to_string()),
        }
    }
    if !pending.is_empty() {
        return Err(msg!("match.map_pending", ids = pending.join(", ")));
    }
    Ok(out)
}

/// Result of applying decisions: new plan resources and assignments, updated pool and warnings.
#[derive(Debug)]
pub struct Applied {
    pub resources: Vec<Value>,
    pub assignments: Vec<Value>,
    pub pool: Value,
    pub renamed: BTreeMap<String, String>,
    pub notes: Vec<Msg>,
}

/// Applies decisions: renames matched resources in the plan to the pool id, adds new ones
/// to the pool and learns the name they arrived with as an alias.
pub fn apply_decisions(plan: &Value, pool: &Value, decisions: &[(String, Decision)]) -> Result<Applied, Msg> {
    let resources: Vec<Value> = plan.get("resources").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut pool_list = pool_resources(pool);
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    let mut notes = vec![];
    let mut overrides: BTreeMap<String, Value> = BTreeMap::new();
    for (rid, d) in decisions {
        let r = resources.iter().find(|x| x["id"] == rid.as_str()).ok_or_else(|| msg!("match.plan_no_resource", id = rid))?;
        let name = field(r, "name").unwrap_or(rid).to_string();
        match d {
            Decision::Ignore => {}
            Decision::Same(pid) => {
                let p = pool_list.iter_mut().find(|x| x["id"] == pid.as_str()).ok_or_else(|| msg!("match.pool_no_resource", id = pid))?;
                let pname = field(p, "name").unwrap_or(pid).to_string();
                if normalize(&name) != normalize(&pname) {
                    let aliases = p.as_object_mut().unwrap().entry("aliases").or_insert_with(|| json!([]));
                    if let Some(a) = aliases.as_array_mut() {
                        if !a.iter().any(|x| x.as_str().is_some_and(|s| normalize(s) == normalize(&name))) {
                            a.push(json!(name));
                            notes.push(msg!("match.note_alias", name = &name, pool_name = &pname));
                        }
                    }
                }
                for k in ["email", "code"] {
                    if field(p, k).is_none() {
                        if let Some(v) = field(r, k) {
                            p[k] = json!(v);
                        }
                    }
                }
                // In the plan it keeps the pool's name; the rest (rates, calendar) belongs to the plan.
                let mut nr = r.clone();
                nr["id"] = json!(pid);
                nr["name"] = json!(pname);
                // Who it is (own or external, company, email) is what the pool says.
                for k in ["kind", "company"] {
                    if let Some(v) = field(p, k) {
                        nr[k] = json!(v);
                    }
                }
                for k in ["email", "code"] {
                    if nr.get(k).is_none() {
                        if let Some(v) = field(p, k) {
                            nr[k] = json!(v);
                        }
                    }
                }
                if rid != pid {
                    renamed.insert(rid.clone(), pid.clone());
                }
                overrides.insert(rid.clone(), nr);
            }
            Decision::New => {
                let mut nid = rid.clone();
                if pool_list.iter().any(|x| x["id"] == nid.as_str()) {
                    let taken: BTreeSet<String> = pool_list.iter().chain(resources.iter()).filter_map(|x| x["id"].as_str().map(String::from)).collect();
                    nid = resource_id(&name, &|c| taken.contains(c));
                    renamed.insert(rid.clone(), nid.clone());
                    let mut nr = r.clone();
                    nr["id"] = json!(nid);
                    overrides.insert(rid.clone(), nr);
                }
                let mut pr = r.clone();
                pr["id"] = json!(nid);
                // Calendars belong to the plan; the pool does not have them.
                if let Some(o) = pr.as_object_mut() {
                    o.shift_remove("calendar");
                    o.shift_remove("extensions");
                }
                notes.push(msg!("match.note_new", name = &name, id = &nid));
                pool_list.push(pr);
            }
        }
    }
    // Two plan resources that turn out to be the same are merged into one.
    let mut out_res: Vec<Value> = vec![];
    for r in &resources {
        let id = r["id"].as_str().unwrap_or("");
        let nr = overrides.get(id).cloned().unwrap_or_else(|| r.clone());
        if out_res.iter().any(|x| x["id"] == nr["id"]) {
            notes.push(msg!("match.note_merged", id = id, other = nr["id"].as_str().unwrap_or("")));
            continue;
        }
        out_res.push(nr);
    }
    let mut out_asg: Vec<Value> = vec![];
    for a in plan.get("assignments").and_then(Value::as_array).into_iter().flatten() {
        let mut na = a.clone();
        if let Some(n) = a["resource"].as_str().and_then(|r| renamed.get(r)) {
            na["resource"] = json!(n);
        }
        if out_asg.iter().any(|x| x["task"] == na["task"] && x["resource"] == na["resource"]) {
            notes.push(msg!("match.note_duplicate_assignment", task = na["task"].as_str().unwrap_or(""),
                resource = na["resource"].as_str().unwrap_or(""), original = a["resource"].as_str().unwrap_or("")));
            continue;
        }
        out_asg.push(na);
    }
    let mut out_pool = pool.clone();
    if !out_pool.is_object() {
        out_pool = new_pool();
    }
    out_pool["resources"] = json!(pool_list);
    Ok(Applied { resources: out_res, assignments: out_asg, pool: out_pool, renamed, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Vec<Value> {
        vec![
            json!({"id": "R-tomas", "name": "Tomás Pérez", "email": "tomas@empresa.com"}),
            json!({"id": "R-montajes", "name": "Montajes SL", "kind": "external"}),
            json!({"id": "R-jose", "name": "José García"}),
            json!({"id": "R-juan", "name": "Juan García"}),
            json!({"id": "R-chema", "name": "José María Gil"}),
        ]
    }

    fn best(name: &str) -> (String, u8, bool) {
        let s = suggest(&json!({"id": "x", "name": name}), &pool());
        let b = s.best().cloned().unwrap_or(Candidate { id: "-".into(), name: "".into(), score: 0, reason: Msg::text("") });
        (b.id, b.score, s.automatic)
    }

    #[test]
    fn normaliza_tildes_y_puntuacion() {
        assert_eq!(normalize("  Tomás  PÉREZ "), "tomas perez");
        assert_eq!(normalize("Montajes S.L."), "montajes sl");
        assert_eq!(resource_id("Tomás Pérez", &|_| false), "R-tomas-perez");
        assert_eq!(resource_id("Tomás Pérez", &|c| c == "R-tomas-perez"), "R-tomas-perez-2");
    }

    #[test]
    fn diminutivos_y_empresas() {
        assert_eq!(best("Tomi"), ("R-tomas".into(), 85, false));
        assert_eq!(best("Tomi Pérez"), ("R-tomas".into(), 92, false));
        assert_eq!(best("Tomas perez"), ("R-tomas".into(), 95, false));
        assert_eq!(best("Montajes S.L."), ("R-montajes".into(), 95, false));
        assert_eq!(best("Montajes"), ("R-montajes".into(), 93, false));
        assert_eq!(best("Pepe García"), ("R-jose".into(), 92, false));
        assert_eq!(best("Chema Gil"), ("R-chema".into(), 92, false));
    }

    #[test]
    fn inicial_ambigua_no_decide_sola() {
        let s = suggest(&json!({"id": "x", "name": "J. García"}), &pool());
        let ids: Vec<(&str, u8)> = s.candidates.iter().map(|c| (c.id.as_str(), c.score)).collect();
        assert_eq!(ids, [("R-jose", 80), ("R-juan", 80)]);
        assert!(!s.automatic);
        assert!(best("Lucía Martín").1 < 80);
    }

    #[test]
    fn solo_correo_o_codigo_es_automatico() {
        let s = suggest(&json!({"id": "x", "name": "T. P.", "email": "TOMAS@empresa.com"}), &pool());
        assert!(s.automatic);
        assert_eq!(s.best().unwrap().score, 100);
        assert!(jaro_winkler("martha", "marhta") > 0.96);
    }

    #[test]
    fn aplicar_mapa_renombra_y_aprende_alias() {
        let plan = json!({"resources": [{"id": "R-tomi", "name": "Tomi"}, {"id": "R-jg", "name": "J. García"}, {"id": "R-x", "name": "X"}],
            "assignments": [{"task": "T1", "resource": "R-tomi", "units": 1}, {"task": "T2", "resource": "R-jg"}]});
        let pool = json!({"hitosPool": "0.1", "resources": pool()});
        let d = vec![("R-tomi".into(), Decision::Same("R-tomas".into())), ("R-jg".into(), Decision::New), ("R-x".into(), Decision::Ignore)];
        let a = apply_decisions(&plan, &pool, &d).unwrap();
        assert_eq!(a.resources[0]["id"], "R-tomas");
        assert_eq!(a.resources[0]["name"], "Tomás Pérez");
        assert_eq!(a.assignments[0]["resource"], "R-tomas");
        assert_eq!(a.pool["resources"][0]["aliases"], json!(["Tomi"]));
        assert_eq!(a.pool["resources"].as_array().unwrap().len(), 6);
        // Next time, Tomi is recognized by the alias.
        let s = suggest(&json!({"id": "y", "name": "tomi"}), a.pool["resources"].as_array().unwrap());
        assert_eq!((s.best().unwrap().score, s.automatic), (95, false));
        assert!(read_map(&proposal(&[s], Lang::Es)).is_err());
    }
}
