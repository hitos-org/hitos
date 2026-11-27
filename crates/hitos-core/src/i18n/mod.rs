// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Human-facing texts in English, Spanish and German.
//!
//! Messages are stored as key + arguments (`Msg`) and translated when shown with
//! `Msg::render(lang)`. The language is always a parameter: the core never reads it from the environment.
//! The `.hitos` format, its fields and the `HIT-` codes are not translated.
//!
//! Catalog: `E(key, en, es, de)` tables in `catalog/`. The `{nombre}` placeholders must be
//! the same in all three languages; a test checks this, and also that every used key exists.

mod catalog;

use std::collections::HashMap;
use std::sync::OnceLock;

/// Text language. `EnUs` is English with MM/DD/YYYY dates; uses the `En` texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    EnUs,
    Es,
    De,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Es, Lang::De];

    /// `en`, `en-US`, `en_GB.UTF-8`, `es-419`, `de-DE`, `German`… Returns `None` if not one of the three.
    pub fn parse(tag: &str) -> Option<Lang> {
        let t = tag.trim().to_lowercase().replace('_', "-");
        let t = t.split(['.', '@']).next().unwrap_or("");
        let (base, region) = match t.split_once('-') {
            Some((b, r)) => (b, r),
            None => (t, ""),
        };
        match base {
            "en" | "english" | "eng" => Some(if region == "us" { Lang::EnUs } else { Lang::En }),
            "es" | "spanish" | "español" | "espanol" | "spa" => Some(Lang::Es),
            "de" | "german" | "deutsch" | "deu" | "ger" => Some(Lang::De),
            _ => None,
        }
    }

    /// Two-letter code: `en`, `es`, `de`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En | Lang::EnUs => "en",
            Lang::Es => "es",
            Lang::De => "de",
        }
    }

    /// In slash dates, the month comes first (en-US only).
    pub fn month_first(self) -> bool {
        self == Lang::EnUs
    }

    fn column(self) -> usize {
        match self {
            Lang::En | Lang::EnUs => 0,
            Lang::Es => 1,
            Lang::De => 2,
        }
    }
}

/// Catalog entry: key, English, Spanish, German.
#[derive(Clone, Copy, Debug)]
pub struct E(pub &'static str, pub &'static str, pub &'static str, pub &'static str);

impl E {
    pub fn get(&self, lang: Lang) -> &'static str {
        [self.1, self.2, self.3][lang.column()]
    }
}

/// Several catalog tables seen as one. Each crate joins its own with the core's.
pub struct Catalog {
    map: HashMap<&'static str, &'static E>,
}

impl Catalog {
    pub fn new(tables: &[&'static [E]]) -> Catalog {
        let mut map = HashMap::new();
        for t in tables {
            for e in t.iter() {
                map.insert(e.0, e);
            }
        }
        Catalog { map }
    }
    pub fn get(&self, lang: Lang, key: &str) -> Option<&'static str> {
        self.map.get(key).map(|e| e.get(lang))
    }
    pub fn contains(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }
}

/// All core tables.
pub fn core_tables() -> &'static [&'static [E]] {
    catalog::TABLES
}

fn core() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| Catalog::new(catalog::TABLES))
}

/// Core catalog text, without arguments. An unknown key is returned as is.
pub fn t(lang: Lang, key: &str) -> String {
    core().get(lang, key).map_or_else(|| key.to_string(), String::from)
}

/// Fills `{nombre}` with the arguments. `{{` and `}}` write braces.
pub fn fill(template: &str, arg: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let c = rest.as_bytes()[i];
        let tail = &rest[i + 1..];
        if c == b'{' && tail.starts_with('{') {
            out.push('{');
            rest = &tail[1..];
        } else if c == b'}' && tail.starts_with('}') {
            out.push('}');
            rest = &tail[1..];
        } else if c == b'{' {
            match tail.find('}') {
                Some(j) => {
                    let name = &tail[..j];
                    match arg(name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push('{');
                            out.push_str(name);
                            out.push('}');
                        }
                    }
                    rest = &tail[j + 1..];
                }
                None => {
                    out.push_str(&rest[i..]);
                    rest = "";
                }
            }
        } else {
            out.push('}');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

/// `{nombre}` placeholders of a template, sorted and deduplicated.
pub fn placeholders(template: &str) -> Vec<String> {
    let mut v = Vec::new();
    let clean = template.replace("{{", "").replace("}}", "");
    let mut rest = clean.as_str();
    while let Some(i) = rest.find('{') {
        let tail = &rest[i + 1..];
        match tail.find('}') {
            Some(j) => {
                v.push(tail[..j].to_string());
                rest = &tail[j + 1..];
            }
            None => break,
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Message argument: ready-made text or another message translated with the same language.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Text(String),
    Msg(Msg),
}

/// Translatable message: catalog key and arguments. An empty key marks a literal text
/// (`Msg::text`), e.g. an error from an external library.
#[derive(Clone, Debug, PartialEq)]
pub struct Msg {
    pub key: &'static str,
    pub args: Vec<(&'static str, Arg)>,
}

pub trait IntoArg {
    fn into_arg(self) -> Arg;
}
impl IntoArg for Msg {
    fn into_arg(self) -> Arg {
        Arg::Msg(self)
    }
}
impl<T: std::fmt::Display> IntoArg for T {
    fn into_arg(self) -> Arg {
        Arg::Text(self.to_string())
    }
}

impl Msg {
    pub fn new(key: &'static str) -> Msg {
        Msg { key, args: Vec::new() }
    }
    /// Untranslated text (user data, library errors).
    pub fn text(s: impl Into<String>) -> Msg {
        Msg { key: "", args: vec![("", Arg::Text(s.into()))] }
    }
    pub fn arg(mut self, name: &'static str, v: impl IntoArg) -> Msg {
        self.args.push((name, v.into_arg()));
        self
    }
    /// Translates with the core catalog.
    pub fn render(&self, lang: Lang) -> String {
        self.render_with(lang, core())
    }
    /// Translates with another catalog (that of a crate joining its own with the core's).
    pub fn render_with(&self, lang: Lang, cat: &Catalog) -> String {
        if self.key.is_empty() {
            return match self.args.first() {
                Some((_, Arg::Text(s))) => s.clone(),
                Some((_, Arg::Msg(m))) => m.render_with(lang, cat),
                None => String::new(),
            };
        }
        let template = cat.get(lang, self.key).or_else(|| core().get(lang, self.key)).unwrap_or(self.key);
        fill(template, &|name| {
            self.args.iter().find(|(n, _)| *n == name).map(|(_, a)| match a {
                Arg::Text(s) => s.clone(),
                Arg::Msg(m) => m.render_with(lang, cat),
            })
        })
    }
}

/// `msg!("clave", nombre = valor, …)` builds a `Msg`.
#[macro_export]
macro_rules! msg {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::Msg::new($key)$(.arg(stringify!($name), $val))*
    };
}

/// Joins texts with commas and the language's conjunction: «A, B and C».
pub fn join_list(lang: Lang, parts: &[String]) -> String {
    match parts.len() {
        0 => String::new(),
        1 => parts[0].clone(),
        n => format!("{} {} {}", parts[..n - 1].join(", "), t(lang, "word.and"), parts[n - 1]),
    }
}

/// Month name (1–12) in the language.
pub fn month_name(lang: Lang, m: i64) -> &'static str {
    const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const ES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    let i = (m.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::En | Lang::EnUs => EN[i],
        Lang::Es => ES[i],
        Lang::De => DE[i],
    }
}

/// Weekday abbreviation (1 = Monday … 7 = Sunday).
pub fn weekday_short(lang: Lang, d: i64) -> &'static str {
    const EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const ES: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    const DE: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
    let i = (d.clamp(1, 7) - 1) as usize;
    match lang {
        Lang::En | Lang::EnUs => EN[i],
        Lang::Es => ES[i],
        Lang::De => DE[i],
    }
}

/// Readable short date: `10/03/2027` (es, en), `10.03.2027` (de), `03/10/2027` (en-US).
pub fn date_short(lang: Lang, y: i64, m: i64, d: i64) -> String {
    match lang {
        Lang::De => format!("{d:02}.{m:02}.{y:04}"),
        Lang::EnUs => format!("{m:02}/{d:02}/{y:04}"),
        _ => format!("{d:02}/{m:02}/{y:04}"),
    }
}

/// Checks on a set of tables: unique keys, non-empty texts and same placeholders.
pub fn check_tables(tables: &[&[E]]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for t in tables {
        for e in t.iter() {
            if !seen.insert(e.0) {
                errors.push(format!("{}: duplicated key", e.0));
            }
            for (l, s) in [("en", e.1), ("es", e.2), ("de", e.3)] {
                if s.trim().is_empty() {
                    errors.push(format!("{}: empty {l}", e.0));
                }
            }
            let p = placeholders(e.1);
            for (l, s) in [("es", e.2), ("de", e.3)] {
                if placeholders(s) != p {
                    errors.push(format!("{}: placeholders differ in {l}: {:?} vs {:?}", e.0, placeholders(s), p));
                }
            }
        }
    }
    errors
}

/// Keys used in the source code: every `"area.clave"` literal whose area (what comes before the
/// first dot) is one of `areas`. For the test that they all exist.
pub fn keys_in_source(src: &str, areas: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, lit) in src.split('"').enumerate() {
        if i % 2 == 0 || lit.is_empty() || !lit.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            continue;
        }
        if let Some((area, rest)) = lit.split_once('.') {
            if !rest.is_empty() && !rest.ends_with('.') && areas.contains(&area) && !lit.ends_with(".rs") {
                out.push(lit.to_string());
            }
        }
    }
    out
}

/// Checks that every key used in the `.rs` files of a directory exists in the catalog.
/// Tests only (reads disk).
pub fn missing_keys_in_dir(dir: &str, cat: &Catalog) -> Vec<String> {
    let mut areas: Vec<&str> = cat.map.keys().chain(core().map.keys()).filter_map(|k| k.split_once('.').map(|x| x.0)).collect();
    areas.sort();
    areas.dedup();
    let mut missing = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(p) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.to_string_lossy().contains("catalog") {
                let src = std::fs::read_to_string(&p).unwrap_or_default();
                for k in keys_in_source(&src, &areas) {
                    if !cat.contains(&k) && !core().contains(&k) {
                        missing.push(format!("{}: {k}", p.display()));
                    }
                }
            }
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idiomas() {
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("en-US"), Some(Lang::EnUs));
        assert_eq!(Lang::parse("en_GB.UTF-8"), Some(Lang::En));
        assert_eq!(Lang::parse("es-419"), Some(Lang::Es));
        assert_eq!(Lang::parse("de-DE"), Some(Lang::De));
        assert_eq!(Lang::parse("de_AT.UTF-8@euro"), Some(Lang::De));
        assert_eq!(Lang::parse("fr"), None);
        assert_eq!(Lang::EnUs.code(), "en");
    }

    #[test]
    fn relleno() {
        assert_eq!(fill("a {x} b {{y}} {z}", &|n| (n == "x").then(|| "1".into())), "a 1 b {y} {z}");
        assert_eq!(placeholders("{b} {a} {b} {{c}}"), vec!["a", "b"]);
    }

    #[test]
    fn catalogo_completo() {
        let errors = check_tables(catalog::TABLES);
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    #[test]
    fn claves_usadas_existen() {
        let missing = missing_keys_in_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"), core());
        assert!(missing.is_empty(), "missing keys:\n{}", missing.join("\n"));
    }

    #[test]
    fn mensajes_por_idioma() {
        let m = crate::msg!("diag.duplicate_id", id = "A");
        assert_eq!(m.render(Lang::En), "Duplicate ID: A");
        assert_eq!(m.render(Lang::Es), "ID duplicado: A");
        assert_eq!(m.render(Lang::De), "Doppelte ID: A");
        assert_eq!(Msg::text("x").render(Lang::De), "x");
        assert_eq!(join_list(Lang::Es, &["a".into(), "b".into(), "c".into()]), "a, b y c");
        assert_eq!(join_list(Lang::De, &["a".into(), "b".into()]), "a und b");
    }
}
