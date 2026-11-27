// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Import plans and progress from tables (CSV or Excel already read as text rows).
//! Columns are recognized by header, in Spanish or English, ignoring accents and case.
//! Anything not understood goes to the report instead of being silently lost.

use crate::calendar::{days_from_civil, parse_duration};
use crate::edit::{calendar_preset, duration_text, parse_predecessors, PRESETS};
use crate::matching::{normalize, resource_id};
use crate::i18n::{Lang, Msg};
use crate::mspdi::{Level, Report};
use crate::msg;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// File text: UTF-8 (with or without BOM), Excel "Unicode Text" UTF-16 or Windows-1252,
/// which is how Spanish Excel saves a CSV.
pub fn decode_text(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(r).into_owned();
    }
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        let u: Vec<u16> = r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_string();
    }
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š',
        '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    b.iter().map(|&c| if (0x80..0xA0).contains(&c) { HIGH[(c - 0x80) as usize] } else { c as char }).collect()
}

/// CSV with `;`, `,` or tab separator (the most frequent in the first line) and double quotes.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or("");
    let count = |c: char| first.chars().filter(|x| *x == c).count();
    let sep = [';', '\t', ','].into_iter().max_by_key(|c| (count(*c), *c == ';')).unwrap_or(';');
    let mut rows = vec![];
    let mut row: Vec<String> = vec![];
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// Excel serial date (days since 1899-12-30) → `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`.
pub fn excel_date(serial: f64) -> String {
    let total = (serial * 1440.0).round() as i64;
    let base = days_from_civil(1899, 12, 30) * 1440;
    let t = crate::calendar::format_instant(base + total);
    if total % 1440 == 0 { t[..10].to_string() } else { t }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Col {
    Id,
    Wbs,
    Level,
    Name,
    Duration,
    Start,
    Finish,
    Preds,
    Resources,
    FixedCost,
    Percent,
    Milestone,
    Remaining,
    ActualStart,
    ActualFinish,
}

fn column(h: &str) -> Option<Col> {
    let k: String = normalize(h).chars().filter(|c| c.is_alphanumeric()).collect();
    Some(match k.as_str() {
        "id" | "uid" | "n" | "no" | "nro" | "num" | "numero" | "codigo" | "code" | "nr" | "nummer" => Col::Id,
        "edt" | "wbs" | "esquema" | "numerodeesquema" | "outlinenumber" | "codigoedt" | "eap" | "psp" | "pspcode" | "gliederungsnummer" => Col::Wbs,
        "nivel" | "niveldeesquema" | "nivelesquema" | "outlinelevel" | "level" | "gliederungsebene" | "ebene" => Col::Level,
        "nombre" | "tarea" | "name" | "taskname" | "task" | "nombredetarea" | "nombredelatarea" | "actividad" | "descripcion" | "vorgangsname" | "vorgang"
        | "beschreibung" | "aufgabe" => Col::Name,
        "duracion" | "duration" | "dur" | "dauer" => Col::Duration,
        "inicio" | "comienzo" | "start" | "fechadeinicio" | "fechainicio" | "startdate" | "anfang" | "beginn" | "anfangstermin" => Col::Start,
        "fin" | "finish" | "end" | "fechadefin" | "fechafin" | "finishdate" | "termino" | "ende" | "endtermin" => Col::Finish,
        "predecesoras" | "predecesores" | "predecesora" | "predecessors" | "predecessor" | "dependencias" | "antecesoras" | "vorganger" | "vorgaenger" => {
            Col::Preds
        }
        "recursos" | "recurso" | "resources" | "resourcenames" | "nombresdelosrecursos" | "nombresderecursos" | "responsable" | "ressourcennamen"
        | "ressourcen" | "ressource" | "verantwortlich" => Col::Resources,
        "costofijo" | "costefijo" | "fixedcost" | "fixekosten" | "festekosten" => Col::FixedCost,
        "completado" | "porcentajecompletado" | "completada" | "complete" | "percentcomplete" | "avance" | "porcentaje" | "pct" | "abgeschlossen"
        | "fertigstellungsgrad" => Col::Percent,
        "hito" | "milestone" | "meilenstein" => Col::Milestone,
        "falta" | "restante" | "duracionrestante" | "remaining" | "remainingduration" | "pendiente" | "verbleibendedauer" | "restdauer" => Col::Remaining,
        "inicioreal" | "comienzoreal" | "actualstart" | "aktuelleranfang" | "istanfang" => Col::ActualStart,
        "finreal" | "actualfinish" | "aktuellesende" | "istende" => Col::ActualFinish,
        _ => return None,
    })
}

struct Header {
    row: usize,
    cols: BTreeMap<Col, usize>,
    unknown: Vec<String>,
    english: bool,
}

/// Header row: the first of the first ten with at least two recognized columns.
fn header(rows: &[Vec<String>], need: Col) -> Result<Header, Msg> {
    for (i, r) in rows.iter().enumerate().take(10) {
        let mut cols = BTreeMap::new();
        let mut unknown = vec![];
        let mut english = 0i32;
        for (j, h) in r.iter().enumerate() {
            let h = h.trim();
            if h.is_empty() {
                continue;
            }
            match column(h) {
                Some(c) => {
                    cols.entry(c).or_insert(j);
                    let n = normalize(h);
                    if ["name", "duration", "start", "finish", "predecessors", "resources", "task", "complete", "milestone"].iter().any(|w| n.contains(w)) {
                        english += 1;
                    }
                }
                None => unknown.push(h.to_string()),
            }
        }
        if cols.len() >= 2 && cols.contains_key(&need) {
            return Ok(Header { row: i, cols, unknown, english: english > 0 });
        }
    }
    Err(match need {
        Col::Name => msg!("table.no_header_name"),
        _ => msg!("table.no_header_id"),
    })
}

fn cell<'a>(r: &'a [String], h: &Header, c: Col) -> &'a str {
    h.cols.get(&c).and_then(|j| r.get(*j)).map_or("", |s| s.trim())
}

/// Hand-written number: `1.234,56 €`, `1,234.56`, `12,5`.
pub fn number(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    if t.is_empty() || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let t = match (t.rfind('.'), t.rfind(',')) {
        (Some(d), Some(c)) if c > d => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        // Commas only: decimal if there is one with at most two digits after it; otherwise thousands.
        (None, Some(c)) => {
            if t.matches(',').count() == 1 && t.len() - c - 1 <= 2 { t.replace(',', ".") } else { t.replace(',', "") }
        }
        _ => t,
    };
    t.parse().ok()
}

/// JSON number without decimals when whole: 1500, not 1500.0.
fn num(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 1e15 { json!(f as i64) } else { json!(f) }
}

/// Duration as written by a person or MS Project in Spanish or English → ISO 8601.
fn duration(s: &str) -> Result<String, Msg> {
    let t = normalize(s).replace('?', "");
    let t = t.trim();
    if t.is_empty() {
        return Err(msg!("table.empty"));
    }
    if let Some(n) = number(t).filter(|_| t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')) {
        return duration_text(&format!("{n}d"));
    }
    let split = t.find(|c: char| c.is_alphabetic()).unwrap_or(t.len());
    let (n, unit) = (t[..split].trim(), t[split..].trim());
    let n = number(n).ok_or_else(|| msg!("table.no_number", value = format!("{s:?}")))?;
    let unit = unit.trim_end_matches('.');
    let (factor, unit) = match unit {
        "hrs" | "hs" | "horas" | "hora" | "h" | "hr" | "hours" | "hour" | "std" | "stunde" | "stunden" => (1.0, "h"),
        "mins" | "min" | "minutos" | "minuto" | "m" | "minutes" | "minute" | "minuten" => (1.0, "m"),
        "d" | "dia" | "dias" | "day" | "days" | "ed" | "edias" | "eday" | "edays" | "t" | "tag" | "tage" | "tagen" | "et" | "etage" => (1.0, "d"),
        "sem" | "semana" | "semanas" | "s" | "w" | "wk" | "wks" | "week" | "weeks" | "wo" | "woche" | "wochen" => (5.0, "d"),
        "mes" | "meses" | "ms" | "mo" | "mon" | "month" | "months" | "monat" | "monate" | "monaten" => (20.0, "d"),
        u => return Err(msg!("table.unknown_unit", unit = format!("{u:?}"))),
    };
    duration_text(&format!("{}{unit}", n * factor))
}

/// ISO → the short form the predecessors column understands: `P2D` → `2d`, `PT4H30M` → `270m`.
fn short_duration(iso: &str) -> String {
    if iso.ends_with('%') {
        return iso.to_string();
    }
    match iso.strip_prefix('P').and_then(|d| d.strip_suffix('D')).filter(|d| d.chars().all(|c| c.is_ascii_digit())) {
        Some(d) => format!("{d}d"),
        None => format!("{}m", parse_duration(iso, 480).unwrap_or(0)),
    }
}

/// Date `2027-01-04`, `04/01/2027`, `lun 4/1/27 8:00`… → ISO. `us` = month first.
fn date(s: &str, us: bool) -> Option<String> {
    let mut t = s.trim().to_string();
    // "lun 04/01/27" or "Mon 1/4/27": drop the weekday.
    if let Some((w, rest)) = t.split_once(' ') {
        if w.chars().all(char::is_alphabetic) {
            t = rest.trim().to_string();
        }
    }
    let (d, time) = match t.split_once(['T', ' ']) {
        Some((a, b)) => (a.to_string(), Some(b.trim().to_string())),
        None => (t.clone(), None),
    };
    let p: Vec<&str> = d.split(['/', '-', '.']).collect();
    if p.len() != 3 {
        return None;
    }
    let n: Vec<i64> = p.iter().map(|x| x.parse::<i64>().ok()).collect::<Option<Vec<_>>>()?;
    let (y, m, day) = if p[0].len() == 4 {
        (n[0], n[1], n[2])
    } else {
        let y = if n[2] < 100 { 2000 + n[2] } else { n[2] };
        if us { (y, n[0], n[1]) } else { (y, n[1], n[0]) }
    };
    let iso = format!("{y:04}-{m:02}-{day:02}");
    crate::calendar::parse_instant(&iso)?;
    match time.filter(|x| !x.is_empty()) {
        None => Some(iso),
        Some(tm) => {
            let (h, mi) = tm.split_once(':')?;
            let (h, mi): (i64, i64) = (h.trim().parse().ok()?, mi.get(..2)?.parse().ok()?);
            if h == 0 && mi == 0 {
                return Some(iso);
            }
            Some(format!("{iso}T{h:02}:{mi:02}"))
        }
    }
}

/// Whether a column's dates are month first: decided by unambiguous values
/// (a 13 in first position is a day) and, failing that, by the headers' language.
fn month_first(values: &[&str], english: bool) -> bool {
    let (mut dm, mut md) = (false, false);
    for v in values {
        let d = v.split_once(' ').filter(|(w, _)| w.chars().all(char::is_alphabetic)).map_or(*v, |x| x.1);
        let p: Vec<i64> = d.split([' ', 'T']).next().unwrap_or("").split(['/', '-', '.']).filter_map(|x| x.parse().ok()).collect();
        if p.len() == 3 && p[0] < 1000 {
            dm |= p[0] > 12;
            md |= p[1] > 12;
        }
    }
    match (dm, md) {
        (true, false) => false,
        (false, true) => true,
        _ => english,
    }
}

fn yes(s: &str) -> bool {
    matches!(normalize(s).as_str(), "si" | "s" | "yes" | "y" | "x" | "1" | "true" | "verdadero" | "ja" | "j" | "wahr")
}

/// Percentage: `50%`, `50` or, if the whole column is Excel fractions, `0.5`.
fn percent(s: &str, fractions: bool) -> Option<i64> {
    let n = number(s)?;
    let p = if !s.contains('%') && fractions { n * 100.0 } else { n };
    let p = p.round() as i64;
    (0..=100).contains(&p).then_some(p)
}

fn fraction_column(values: &[&str]) -> bool {
    let nums: Vec<f64> = values.iter().filter(|v| !v.contains('%')).filter_map(|v| number(v)).collect();
    !nums.is_empty() && nums.iter().all(|n| (0.0..=1.0).contains(n)) && nums.iter().any(|n| n.fract() != 0.0)
}

/// Resources column: `Ana[50%]; Montajes SL; Hormigón[38 m3]`.
fn resource_cells(s: &str) -> Vec<(String, Option<String>)> {
    let sep = if s.contains(';') { ';' } else { ',' };
    // The separator doesn't count inside brackets: "Hormigón[38,5 m3]".
    let mut parts = vec![];
    let (mut depth, mut cur) = (0, String::new());
    for c in s.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            c if c == sep && depth == 0 => {
                parts.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    parts.push(cur);
    parts
        .iter()
        .map(|x| x.trim())
        .filter(|x| !x.is_empty())
        .map(|x| match x.split_once('[') {
            Some((n, rest)) => (n.trim().to_string(), Some(rest.trim_end_matches(']').trim().to_string())),
            None => (x.to_string(), None),
        })
        .collect()
}

/// Options of `hitos convert plan.xlsx`.
pub struct TableOptions<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// Project start; if missing, the first start date in the table or `today`.
    pub start: Option<&'a str>,
    pub today: &'a str,
    pub calendar: &'a str,
    /// Language of the report and of row labels.
    pub lang: Lang,
}

/// Converts a table into a plan. Rows are text cells; the header is found automatically.
pub fn import_table(rows: &[Vec<String>], o: &TableOptions) -> Result<(Value, Report), Msg> {
    let cal = calendar_preset(o.calendar).ok_or_else(|| msg!("edit.unknown_calendar_preset", name = o.calendar, options = PRESETS.join(", ")))?;
    let h = header(rows, Col::Name)?;
    let mut report = Report::new(o.lang);
    for u in &h.unknown {
        report.note("HIT-X401", Level::Lost, "table.x401", u.clone());
    }
    let body: Vec<(usize, &Vec<String>)> = rows.iter().enumerate().skip(h.row + 1).filter(|(_, r)| r.iter().any(|c| !c.trim().is_empty())).collect();
    let col_values = |c: Col| -> Vec<&str> { body.iter().map(|(_, r)| cell(r, &h, c)).filter(|v| !v.is_empty()).collect() };
    let us = month_first(&[col_values(Col::Start), col_values(Col::ActualStart), col_values(Col::ActualFinish)].concat(), h.english);
    let fractions = fraction_column(&col_values(Col::Percent));
    if h.cols.contains_key(&Col::Finish) {
        report.note("HIT-X411", Level::Approximated, "table.x411", report.t("table.col_finish"));
    }

    // Valid rows: those with a name. Level from WBS, outline level or indentation.
    struct Row<'a> {
        line: usize,
        cells: &'a [String],
        name: String,
        level: usize,
        id: String,
    }
    let name_col = h.cols[&Col::Name];
    let indent = |r: &[String]| r.get(name_col).map_or(0, |s| s.chars().take_while(|c| *c == ' ' || *c == '\u{a0}' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>());
    let indents: BTreeSet<usize> = body.iter().map(|(_, r)| indent(r)).collect();
    let by_wbs = !col_values(Col::Wbs).is_empty();
    let by_level = !by_wbs && !col_values(Col::Level).is_empty();
    let mut list: Vec<Row> = vec![];
    for (line, r) in &body {
        let name = cell(r, &h, Col::Name).to_string();
        if name.is_empty() {
            report.note("HIT-X410", Level::Lost, "table.x410_no_name", msg!("table.row", n = line + 1).render(o.lang));
            continue;
        }
        let level = if by_wbs {
            let w = cell(r, &h, Col::Wbs).trim_end_matches('.');
            if w == "0" { 0 } else { w.split('.').filter(|x| !x.is_empty()).count().max(1) }
        } else if by_level {
            cell(r, &h, Col::Level).parse::<usize>().unwrap_or(1)
        } else {
            indents.iter().position(|i| *i == indent(r)).unwrap_or(0) + 1
        };
        if level == 0 {
            report.note("HIT-X410", Level::Lost, "table.x410_project_row", name.clone());
            continue;
        }
        list.push(Row { line: *line, cells: r, name, level, id: String::new() });
    }
    if list.is_empty() {
        return Err(msg!("table.no_rows"));
    }
    // Ids: those in the Id column (numbers are written T<n>); if missing or repeated, the row.
    let mut used = BTreeSet::new();
    for (i, r) in list.iter_mut().enumerate() {
        let raw = cell(r.cells, &h, Col::Id);
        let want = if raw.is_empty() {
            format!("T{}", i + 1)
        } else if raw.chars().all(|c| c.is_ascii_digit()) {
            format!("T{}", raw.trim_start_matches('0'))
        } else {
            raw.chars().filter(|c| !c.is_whitespace() && *c != '/' && *c != '~').collect()
        };
        r.id = if !want.is_empty() && used.insert(want.clone()) {
            want
        } else {
            let alt = (i + 1..).map(|n| format!("T{n}")).find(|c| !used.contains(c)).unwrap();
            report.note("HIT-X412", Level::Approximated, "table.x412_id", format!("{} → {alt}", r.name));
            used.insert(alt.clone());
            alt
        };
    }

    // Hierarchy: the parent is the last row with a lower level.
    let mut parent: Vec<Option<usize>> = vec![None; list.len()];
    let mut stack: Vec<usize> = vec![];
    for i in 0..list.len() {
        while stack.last().is_some_and(|&j| list[j].level >= list[i].level) {
            stack.pop();
        }
        if let Some(&j) = stack.last() {
            if list[i].level > list[j].level + 1 {
                report.note("HIT-X413", Level::Approximated, "table.x413", list[i].name.clone());
            }
            parent[i] = Some(j);
        }
        stack.push(i);
    }
    let has_children: BTreeSet<usize> = parent.iter().flatten().copied().collect();

    let ids_doc = json!({"items": list.iter().map(|r| json!({"id": r.id})).collect::<Vec<_>>()});
    let mut items = vec![];
    let mut links: Vec<Value> = vec![];
    let mut resources: Vec<Value> = vec![];
    let mut res_by_name: BTreeMap<String, String> = BTreeMap::new();
    let mut assignments: Vec<Value> = vec![];
    let mut first_start: Option<String> = None;
    let mut progress: Vec<(String, i64, Option<String>, Option<String>)> = vec![];
    for (i, r) in list.iter().enumerate() {
        let label = format!("{} {}", msg!("table.row", n = r.line + 1).render(o.lang), r.name);
        let mut it = Map::new();
        it.insert("id".into(), json!(r.id));
        let summary = has_children.contains(&i);
        let dur_text = cell(r.cells, &h, Col::Duration);
        let mut dur = None;
        if !summary {
            dur = match duration(dur_text) {
                Ok(d) => Some(d),
                Err(_) if dur_text.is_empty() => {
                    report.note("HIT-X404", Level::Approximated, "table.x404", label.clone());
                    Some("P1D".into())
                }
                Err(e) => {
                    report.note("HIT-X402", Level::Approximated, "table.x402_default", format!("{label}: {dur_text} ({})", e.render(o.lang)));
                    Some("P1D".into())
                }
            };
        }
        let zero = dur.as_deref().and_then(|d| parse_duration(d, 480)) == Some(0);
        let milestone_flag = yes(cell(r.cells, &h, Col::Milestone));
        let kind = if summary {
            "summary"
        } else if zero || milestone_flag {
            if milestone_flag && !zero {
                report.note("HIT-X408", Level::Approximated, "table.x408", label.clone());
            }
            "milestone"
        } else {
            "task"
        };
        it.insert("type".into(), json!(kind));
        it.insert("name".into(), json!(r.name));
        if let Some(p) = parent[i] {
            it.insert("parent".into(), json!(list[p].id));
        }
        if kind == "task" {
            it.insert("duration".into(), json!(dur));
        }
        // Predecessors: numbers = Id (or row if there is no Id column); types in Spanish (FC, CC, CF) or English.
        let preds_text = cell(r.cells, &h, Col::Preds);
        let mut has_pred = false;
        for tok in preds_text.split([';', ',']).map(str::trim).filter(|t| !t.is_empty()) {
            let digits: String = tok.chars().take_while(char::is_ascii_digit).collect();
            let (head, rest) = if digits.is_empty() { ("".to_string(), tok.to_string()) } else { (digits.clone(), tok[digits.len()..].to_string()) };
            let up = rest.to_uppercase();
            let rest = match up.get(..2) {
                Some("FC") => format!("FS{}", &rest[2..]),
                Some("CC") => format!("SS{}", &rest[2..]),
                Some("CF") => format!("SF{}", &rest[2..]),
                _ => rest.clone(),
            };
            let id = if head.is_empty() {
                String::new()
            } else if list.iter().any(|x| x.id == format!("T{}", head.trim_start_matches('0'))) {
                format!("T{}", head.trim_start_matches('0'))
            } else {
                head.clone()
            };
            // Lag in Spanish: "+2 días" → "+2d".
            let rest = match rest.find(['+', '-']) {
                Some(k) => {
                    let lag = &rest[k + 1..];
                    let lag_iso = if lag.trim().ends_with('%') { Ok(lag.trim().to_string()) } else { duration(lag) };
                    match lag_iso {
                        Ok(l) => format!("{}{}{}", &rest[..k], &rest[k..k + 1], short_duration(&l)),
                        Err(_) => rest.clone(),
                    }
                }
                None => rest,
            };
            match parse_predecessors(&ids_doc, &format!("{id}{rest}")) {
                Ok(ps) => {
                    for p in ps {
                        if p.id == r.id {
                            continue;
                        }
                        let mut l = json!({"from": p.id, "to": r.id, "type": p.kind});
                        if let Some(lag) = p.lag {
                            l["lag"] = json!(lag);
                        }
                        links.push(l);
                        has_pred = true;
                    }
                }
                Err(e) => report.note("HIT-X403", Level::Lost, "table.x403", format!("{label}: {tok} ({})", e.render(o.lang))),
            }
        }
        let start_text = cell(r.cells, &h, Col::Start);
        if !start_text.is_empty() {
            match date(start_text, us) {
                Some(d) => {
                    if first_start.as_ref().is_none_or(|f| d < *f) {
                        first_start = Some(d.clone());
                    }
                    if kind != "summary" && !has_pred {
                        it.insert("constraint".into(), json!({"type": "SNET", "date": d}));
                    }
                }
                None => report.note("HIT-X405", Level::Lost, "table.x405", format!("{label}: {start_text}")),
            }
        }
        if kind != "summary" {
            let fc = cell(r.cells, &h, Col::FixedCost);
            if !fc.is_empty() {
                match number(fc) {
                    Some(n) if n != 0.0 => {
                        it.insert("fixedCost".into(), num(n));
                    }
                    Some(_) => {}
                    None => report.note("HIT-X412", Level::Lost, "table.x412_cost", format!("{label}: {fc}")),
                }
            }
            let pc = cell(r.cells, &h, Col::Percent);
            let pct = if pc.is_empty() { None } else { percent(pc, fractions) };
            if !pc.is_empty() && pct.is_none() {
                report.note("HIT-X412", Level::Lost, "table.x412_percent", format!("{label}: {pc}"));
            }
            let real = |c: Col, report: &mut Report| {
                let v = cell(r.cells, &h, c);
                if v.is_empty() || matches!(normalize(v).as_str(), "na" | "nd") {
                    return None;
                }
                let d = date(v, us);
                if d.is_none() {
                    report.note("HIT-X405", Level::Lost, "table.x405", format!("{label}: {v}"));
                }
                d
            };
            let (a_start, a_finish) = (real(Col::ActualStart, &mut report), real(Col::ActualFinish, &mut report));
            if pct.is_some_and(|p| p > 0) || a_start.is_some() || a_finish.is_some() {
                progress.push((r.id.clone(), pct.unwrap_or(0), a_start, a_finish));
            }
            for (rname, spec) in resource_cells(cell(r.cells, &h, Col::Resources)) {
                let key = normalize(&rname);
                let (mut units, mut qty, mut unit_label) = (None, None, None);
                if let Some(sp) = &spec {
                    let label_part: String = sp.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ')).trim().to_string();
                    let n = number(&sp[..sp.len() - label_part.len()]);
                    match (n, label_part.as_str()) {
                        (Some(n), "%") => units = Some(n / 100.0),
                        (Some(n), "") => units = Some(n),
                        (Some(n), l) => {
                            qty = Some(n);
                            unit_label = Some(l.to_string());
                        }
                        _ => report.note("HIT-X407", Level::Lost, "table.x407", format!("{label}: {rname}[{sp}]")),
                    }
                }
                let rid = match res_by_name.get(&key) {
                    Some(id) => id.clone(),
                    None => {
                        let taken: BTreeSet<String> = resources.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect();
                        let id = resource_id(&rname, &|c| taken.contains(c));
                        let mut v = json!({"id": id, "name": rname, "type": if qty.is_some() { "material" } else { "work" }, "kind": "internal"});
                        if let Some(l) = &unit_label {
                            v["unit"] = json!(l);
                        }
                        resources.push(v);
                        res_by_name.insert(key, id.clone());
                        id
                    }
                };
                if assignments.iter().any(|a| a["task"] == r.id.as_str() && a["resource"] == rid.as_str()) {
                    continue;
                }
                let rtype = resources.iter().find(|x| x["id"] == rid.as_str()).and_then(|x| x["type"].as_str()).unwrap_or("work").to_string();
                let mut a = json!({"task": r.id, "resource": rid});
                if rtype == "material" {
                    a["quantity"] = num(qty.or(units).unwrap_or(1.0));
                } else if let Some(u) = units.filter(|u| *u > 0.0) {
                    a["units"] = num(u);
                }
                assignments.push(a);
            }
        }
        items.push(Value::Object(it));
        report.count(match kind {
            "summary" => "summaries",
            "milestone" => "milestones",
            _ => "tasks",
        }, 1);
    }
    // A summary task isn't linked to what it contains.
    let inside = |a: &str, b: &str| {
        let pos = |id: &str| list.iter().position(|x| x.id == id);
        let mut cur = pos(b).and_then(|i| parent[i]);
        while let Some(p) = cur {
            if list[p].id == a {
                return true;
            }
            cur = parent[p];
        }
        false
    };
    let mut seen = BTreeSet::new();
    links.retain(|l| {
        let (f, t) = (l["from"].as_str().unwrap_or(""), l["to"].as_str().unwrap_or(""));
        if inside(f, t) || inside(t, f) {
            report.note("HIT-X403", Level::Lost, "table.x403", format!("{f} → {t}: {}", report.t("table.summary_contains")));
            return false;
        }
        seen.insert((f.to_string(), t.to_string()))
    });
    report.count("links", links.len());
    report.count("resources", resources.len());
    report.count("assignments", assignments.len());

    let start = o.start.map(String::from).or(first_start.map(|s| s[..10].to_string())).unwrap_or_else(|| o.today.to_string());
    crate::calendar::parse_instant(&start).ok_or_else(|| msg!("edit.bad_start_date", value = &start))?;
    let mut doc = json!({"hitos": "0.1",
        "project": {"id": o.id, "name": o.name, "start": start, "calendar": o.calendar},
        "calendars": [cal], "items": items, "links": links});
    if !resources.is_empty() {
        doc["resources"] = json!(resources);
        doc["assignments"] = json!(assignments);
    }
    // Progress: like `hitos progress`, so a % without actual start takes the calculated start.
    if !progress.is_empty() {
        match apply_progress(&doc, &progress) {
            Ok(d) => {
                report.count("progress", progress.len());
                doc = d;
            }
            Err(e) => report.note("HIT-X414", Level::Lost, "table.x414", e.render(o.lang)),
        }
    }
    Ok((doc, report))
}

fn apply_progress(doc: &Value, rows: &[(String, i64, Option<String>, Option<String>)]) -> Result<Value, Msg> {
    let first = |d: &[crate::Diagnostic]| d.iter().find(|x| x.is_error()).or(d.first()).map_or(Msg::text(""), |x| x.msg.clone());
    let (plan, d) = crate::model::parse_plan(&crate::reference::calculable(doc));
    let plan = plan.ok_or_else(|| first(&d))?;
    let s = crate::schedule::schedule(plan, crate::Options::default()).map_err(|d| first(&d))?;
    let mut ops = vec![];
    for (id, pct, a, f) in rows {
        let p = (*pct > 0 || (a.is_none() && f.is_none())).then_some(*pct);
        ops.extend(crate::edit::progress(doc, &s, id, p, None, a.as_deref(), f.as_deref(), Lang::En)?);
    }
    crate::ops::apply(doc, &ops).map_err(|d| first(&d))
}

/// Progress from a table: columns id, %, remaining, actual start and actual finish. Returns the operations for
/// a transaction and the report of rows that couldn't be used.
pub fn progress_ops(doc: &Value, s: &crate::schedule::Schedule, rows: &[Vec<String>], lang: Lang) -> Result<(Vec<Value>, Report), Msg> {
    let h = header(rows, Col::Id).or_else(|_| header(rows, Col::Name))?;
    let mut report = Report::new(lang);
    for u in &h.unknown {
        report.note("HIT-X401", Level::Lost, "table.x401", u.clone());
    }
    let body: Vec<(usize, &Vec<String>)> = rows.iter().enumerate().skip(h.row + 1).filter(|(_, r)| r.iter().any(|c| !c.trim().is_empty())).collect();
    let values = |c: Col| -> Vec<&str> { body.iter().map(|(_, r)| cell(r, &h, c)).filter(|v| !v.is_empty()).collect() };
    let us = month_first(&[values(Col::ActualStart), values(Col::ActualFinish)].concat(), h.english);
    let fractions = fraction_column(&values(Col::Percent));
    let items: Vec<&Value> = doc["items"].as_array().into_iter().flatten().collect();
    let mut ops = vec![];
    for (line, r) in body {
        let label = msg!("table.row", n = line + 1).render(lang);
        let raw = cell(r, &h, Col::Id);
        let name = cell(r, &h, Col::Name);
        let by_id = |k: &str| items.iter().find(|x| x["id"] == k).and_then(|x| x["id"].as_str());
        let found = by_id(raw)
            .or_else(|| by_id(&format!("T{raw}")))
            .or_else(|| {
                let m: Vec<&&Value> = items.iter().filter(|x| !name.is_empty() && x["name"].as_str().is_some_and(|n| normalize(n) == normalize(name))).collect();
                if m.len() == 1 { m[0]["id"].as_str() } else { None }
            });
        let Some(id) = found else {
            report.note("HIT-X420", Level::Lost, "table.x420", format!("{label}: {raw} {name}"));
            continue;
        };
        let pc = cell(r, &h, Col::Percent);
        let pct = if pc.is_empty() { None } else { percent(pc, fractions) };
        if !pc.is_empty() && pct.is_none() {
            report.note("HIT-X412", Level::Lost, "table.x412_percent", format!("{label}: {pc}"));
            continue;
        }
        let rem = cell(r, &h, Col::Remaining);
        let rem = if rem.is_empty() {
            None
        } else {
            match duration(rem) {
                Ok(d) => Some(d),
                Err(e) => {
                    report.note("HIT-X402", Level::Lost, "table.x402", format!("{label}: {rem} ({})", e.render(lang)));
                    continue;
                }
            }
        };
        let mut bad = false;
        let mut real = |c: Col| {
            let v = cell(r, &h, c);
            if v.is_empty() || matches!(normalize(v).as_str(), "na" | "nd") {
                return None;
            }
            let d = date(v, us);
            if d.is_none() {
                report.note("HIT-X405", Level::Lost, "table.x405", format!("{label}: {v}"));
                bad = true;
            }
            d
        };
        let (a, f) = (real(Col::ActualStart), real(Col::ActualFinish));
        if bad {
            continue;
        }
        if pct.is_none() && rem.is_none() && a.is_none() && f.is_none() {
            continue;
        }
        match crate::edit::progress(doc, s, id, pct, rem.as_deref(), a.as_deref(), f.as_deref(), Lang::En) {
            Ok(o) => {
                ops.extend(o);
                report.count("tasks", 1);
            }
            Err(e) => report.note("HIT-X421", Level::Lost, "table.x421", format!("{label} {id}: {}", e.render(lang))),
        }
    }
    Ok((ops, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(csv: &str) -> Vec<Vec<String>> {
        parse_csv(csv)
    }

    fn opts() -> TableOptions<'static> {
        TableOptions { id: "p", name: "Prueba", start: Some("2027-01-04"), today: "2027-01-01", calendar: "lun-vie-8-17", lang: Lang::Es }
    }

    #[test]
    fn csv_con_comillas_y_separador() {
        let r = rows("Nombre;Duración\n\"Obra; fase 1\";3 días\r\n\"Dice \"\"hola\"\"\";2d\n");
        assert_eq!(r[1], vec!["Obra; fase 1", "3 días"]);
        assert_eq!(r[2][0], "Dice \"hola\"");
        assert_eq!(decode_text(&[0x41, 0xF1, 0x80]), "Añ€");
        assert_eq!(excel_date(46391.0), "2027-01-04");
        assert_eq!(number("1.234,56 €"), Some(1234.56));
        assert_eq!(number("1,234.5"), Some(1234.5));
        assert_eq!(duration("1 sem").unwrap(), "P5D");
        assert_eq!(duration("4 hrs").unwrap(), "PT4H");
        assert_eq!(duration("3 días?").unwrap(), "P3D");
        assert_eq!(date("lun 04/01/27", false).unwrap(), "2027-01-04");
        assert_eq!(date("1/4/2027 8:00", true).unwrap(), "2027-01-04T08:00");
    }

    #[test]
    fn plan_por_edt_con_predecesoras_y_recursos() {
        let csv = "Id;EDT;Nombre;Duración;Predecesoras;Recursos;Costo fijo;Hito;Color\n\
                   1;1;Obra;;;;;;rojo\n\
                   2;1.1;Cimientos;3 días;;\"Ana[50%]; Montajes SL\";1.000,50 €;;\n\
                   3;1.2;Muros;2d;2FC+1 día;Montajes SL;;;\n\
                   4;2;Entrega;0;3;;;sí;\n\
                   5;2.1;Raro;3 lunas;9;;;;\n";
        let (doc, report) = import_table(&rows(csv), &opts()).unwrap();
        let items = doc["items"].as_array().unwrap();
        assert_eq!(items[0]["type"], "summary");
        assert_eq!(items[1]["parent"], "T1");
        assert_eq!(items[1]["duration"], "P3D");
        assert_eq!(items[1]["fixedCost"], json!(1000.5));
        assert_eq!(items[3]["type"], "summary");
        assert_eq!(items[4]["duration"], "P1D");
        assert_eq!(doc["links"][0], json!({"from": "T2", "to": "T3", "type": "FS", "lag": "P1D"}));
        assert_eq!(doc["links"][1], json!({"from": "T3", "to": "T4", "type": "FS"}));
        assert_eq!(doc["resources"][0], json!({"id": "R-ana", "name": "Ana", "type": "work", "kind": "internal"}));
        assert_eq!(doc["assignments"][0], json!({"task": "T2", "resource": "R-ana", "units": 0.5}));
        assert_eq!(doc["assignments"].as_array().unwrap().len(), 3);
        let (d2, _) = import_table(&rows("Nombre;Duración;Recursos
A;1d;Hormigón[38,5 m3]
"), &opts()).unwrap();
        assert_eq!(d2["assignments"][0]["quantity"], json!(38.5));
        assert_eq!(d2["resources"][0]["unit"], "m3");
        assert!(report.notes["HIT-X401"].items.contains(&"Color".to_string()));
        assert!(report.notes.contains_key("HIT-X402"));
        assert!(report.notes.contains_key("HIT-X403"));
        let (out, d) = crate::schedule_document(&doc, crate::Options::default()).unwrap();
        assert!(!d.iter().any(|x| x.is_error()));
        assert_eq!(out["computed"]["items"]["T3"]["finish"], "2027-01-11T17:00");
    }

    #[test]
    fn sangria_inicio_y_avance() {
        let csv = "Tarea,Duration,Start,% Complete\nFase,,,\n  A,2d,2027-01-05,50%\n  B,1d,,\nC,0,,\n";
        let (doc, _) = import_table(&rows(csv), &opts()).unwrap();
        let items = doc["items"].as_array().unwrap();
        assert_eq!(items[1]["parent"], "T1");
        assert_eq!(items[1]["constraint"], json!({"type": "SNET", "date": "2027-01-05"}));
        assert_eq!(items[1]["percentComplete"], 50);
        assert_eq!(items[1]["actualStart"], "2027-01-05T08:00");
        assert!(items[3].get("parent").is_none());
        assert_eq!(items[3]["type"], "milestone");
    }

    #[test]
    fn avance_desde_tabla() {
        let csv = "Id;Nombre;Duración\n1;A;2d\n2;B;3d\n";
        let (doc, _) = import_table(&rows(csv), &opts()).unwrap();
        let (plan, _) = crate::model::parse_plan(&doc);
        let s = crate::schedule::schedule(plan.unwrap(), crate::Options::default()).unwrap();
        let prog = rows("ID;% completado;Falta;Inicio real;Fin real\nT1;100;;04/01/2027;05/01/2027\n2;40;2d;;\n9;10;;;\n");
        let (ops, report) = progress_ops(&doc, &s, &prog, Lang::Es).unwrap();
        let after = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(after["items"][0]["actualFinish"], "2027-01-05");
        assert_eq!(after["items"][1]["percentComplete"], 40);
        assert_eq!(after["items"][1]["remainingDuration"], "P2D");
        assert_eq!(report.notes["HIT-X420"].items.len(), 1);
    }
}
