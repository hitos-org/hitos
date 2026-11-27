// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! CLI language: choice (`--lang`, `HITOS_LANG`, system language, English), catalog
//! (core + runtime + CLI) and option normalization (English alias → internal Spanish name).

use hitos_core::i18n::{Catalog, Lang, Msg, E};
use std::sync::OnceLock;

static LANG: OnceLock<Lang> = OnceLock::new();

/// Sets the CLI language (once, at startup).
pub fn set(l: Lang) {
    let _ = LANG.set(l);
}

/// Language of the CLI texts; English if not set (tests).
pub fn lang() -> Lang {
    LANG.get().copied().unwrap_or(Lang::En)
}

/// Catalog tables: core, runtime and CLI.
pub fn all_tables() -> Vec<&'static [E]> {
    let mut v: Vec<&'static [E]> = hitos_runtime::i18n::tables();
    v.extend_from_slice(crate::catalog::TABLES);
    v
}

/// Catalog that translates everything the CLI shows.
pub fn cat() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| Catalog::new(&all_tables()))
}

/// Translates a message into the CLI language.
pub fn tr(m: &Msg) -> String {
    m.render_with(lang(), cat())
}

/// Translates a message into a given language (`hitos serve` responses follow each request's).
pub fn tr_in(l: Lang, m: &Msg) -> String {
    m.render_with(l, cat())
}

/// Picks the language: `--lang` > `HITOS_LANG` > system language (in order) > English.
/// A value that is not one of the three languages is skipped.
pub fn choose(flag: Option<&str>, env: Option<&str>, locales: &[Option<String>]) -> Lang {
    flag.and_then(Lang::parse)
        .or_else(|| env.and_then(Lang::parse))
        .or_else(|| locales.iter().flatten().filter(|l| !l.is_empty()).find_map(|l| Lang::parse(l)))
        .unwrap_or(Lang::En)
}

/// System languages, in order of preference: LC_ALL, LC_MESSAGES, LANG and, on Windows, the user's.
pub fn system_locales() -> Vec<Option<String>> {
    let mut v: Vec<Option<String>> = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .map(|k| std::env::var(k).ok().filter(|s| !matches!(s.as_str(), "" | "C" | "POSIX") && !s.starts_with("C.")))
        .collect();
    v.push(windows_locale());
    v
}

#[cfg(windows)]
fn windows_locale() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    // SAFETY: the buffer has the given length (LOCALE_NAME_MAX_LENGTH = 85).
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

#[cfg(not(windows))]
fn windows_locale() -> Option<String> {
    None
}

/// Removes `--lang X` / `--lang=X` from the arguments and returns X.
pub fn take_lang(args: &mut Vec<String>) -> Option<String> {
    let mut found = None;
    let mut i = 0;
    while i < args.len() {
        if let Some(v) = args[i].strip_prefix("--lang=") {
            found = Some(v.to_string());
            args.remove(i);
        } else if args[i] == "--lang" {
            args.remove(i);
            if i < args.len() {
                found = Some(args.remove(i));
            } else {
                found = Some(String::new());
            }
        } else {
            i += 1;
        }
    }
    found
}

/// English alias → internal (Spanish) name of each option. `--remaining`, `--to` and `--all`
/// work in several commands: each command also accepts the internal name they translate to.
pub const FLAG_ALIASES: &[(&str, &str)] = &[
    ("--name", "--nombre"),
    ("--start", "--inicio"),
    ("--currency", "--moneda"),
    ("--from", "--desde"),
    ("--calendar", "--calendario"),
    ("--duration", "--duracion"),
    ("--under", "--bajo"),
    ("--after", "--despues"),
    ("--before", "--antes"),
    ("--class", "--clase"),
    ("--deadline", "--fecha-limite"),
    ("--finish", "--fin"),
    ("--constraint", "--restriccion"),
    ("--resources", "--recursos"),
    ("--fixed-cost", "--costo-fijo"),
    ("--cascade", "--cascada"),
    ("--level", "--nivel"),
    ("--costs", "--costos"),
    ("--note", "--nota"),
    ("--remaining", "--restante"),
    ("--type", "--tipo"),
    ("--lag", "--desfase"),
    ("--strength", "--fuerza"),
    ("--rate", "--tarifa"),
    ("--external", "--externo"),
    ("--internal", "--propio"),
    ("--company", "--empresa"),
    ("--group", "--grupo"),
    ("--per-use", "--por-uso"),
    ("--per-unit", "--por-unidad"),
    ("--unit", "--unidad"),
    ("--capacity", "--capacidad"),
    ("--to", "--hasta"),
    ("--step", "--paso"),
    ("--hours", "--horario"),
    ("--clear", "--quitar"),
    ("--quantity", "--cantidad"),
    ("--amount", "--importe"),
    ("--units", "--unidades"),
    ("--days", "--dias"),
    ("--day", "--dia"),
    ("--nonworking", "--libre"),
    ("--hours-per-day", "--horas-dia"),
    ("--date", "--fecha"),
    ("--yearly", "--anual"),
    ("--active", "--activa"),
    ("--only", "--solo"),
    ("--compare", "--comparar"),
    ("--status-date", "--estado"),
    ("--up-to-date", "--al-dia"),
    ("--recipe", "--receta"),
    ("--notify", "--avisar"),
    ("--agent", "--agente"),
    ("--role", "--rol"),
    ("--task", "--tarea"),
    ("--program", "--programa"),
    ("--publish", "--publicar"),
    ("--open", "--abrir"),
    ("--port", "--puerto"),
    ("--prefix", "--prefijo"),
    ("--tables", "--tablas"),
    ("--impact", "--impacto"),
    ("--reason", "--motivo"),
    ("--sheet", "--hoja"),
    ("--interactive", "--interactivo"),
    ("--propose-map", "--proponer-mapa"),
    ("--map", "--mapa"),
    ("--without", "--sin"),
    ("--keep", "--mantener"),
    ("--all", "--todo"),
    ("--key", "--clave"),
    ("--needs", "--necesita"),
    ("--delivers", "--entrega"),
    ("--suggest", "--sugerir"),
    ("--weeks", "--semanas"),
    ("--for", "--para"),
    ("--person", "--persona"),
    ("--progress", "--avance"),
    ("--critical-slack", "--holgura-critica"),
];

/// English subcommands → internal name (position 1 after the command).
const SUB_ALIASES: &[(&str, &str, &str)] = &[
    ("resource", "absence", "ausencia"),
    ("resource", "availability", "disponible"),
    ("trigger", "recetas", "recipes"),
];

/// Normalizes the arguments: splits `--option=value`, replaces English aliases with the internal
/// name and English subcommands with theirs. The rest of the program only sees internal names.
pub fn normalize(args: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(args.len());
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            if k.starts_with("--") && k.len() > 2 && k[2..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                out.push(k.to_string());
                out.push(v.to_string());
                continue;
            }
        }
        out.push(a);
    }
    for a in out.iter_mut() {
        if let Some((_, es)) = FLAG_ALIASES.iter().find(|(en, _)| en == a) {
            *a = es.to_string();
        }
    }
    if let (Some(cmd), Some(sub)) = (out.first().cloned(), out.get(1).cloned()) {
        if let Some(x) = SUB_ALIASES.iter().find(|(c, s, _)| *c == cmd && *s == sub) {
            out[1] = x.2.to_string();
        }
        if cmd == "open" {
            out[0] = "serve".into();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn precedencia_del_idioma() {
        let loc = vec![Some("de_DE.UTF-8".to_string())];
        assert_eq!(choose(Some("es"), Some("en"), &loc), Lang::Es);
        assert_eq!(choose(None, Some("en-US"), &loc), Lang::EnUs);
        assert_eq!(choose(None, None, &loc), Lang::De);
        assert_eq!(choose(None, None, &[None, Some("es_ES".into())]), Lang::Es);
        assert_eq!(choose(None, None, &[]), Lang::En);
        // An unknown value is skipped.
        assert_eq!(choose(Some("fr"), Some("xx"), &loc), Lang::De);
        assert_eq!(choose(None, None, &[Some("fr_FR".into())]), Lang::En);
    }

    #[test]
    fn quita_lang() {
        let mut a = v(&["show", "--lang", "de", "p.hitos"]);
        assert_eq!(take_lang(&mut a).as_deref(), Some("de"));
        assert_eq!(a, v(&["show", "p.hitos"]));
        let mut a = v(&["--lang=es", "show"]);
        assert_eq!(take_lang(&mut a).as_deref(), Some("es"));
        assert_eq!(a, v(&["show"]));
        let mut a = v(&["show"]);
        assert_eq!(take_lang(&mut a), None);
    }

    #[test]
    fn alias_de_opciones() {
        let a = normalize(v(&["add", "p.hitos", "task", "X", "--duration", "3d", "--under=F1", "--fixed-cost", "5", "--pred", "T1"]));
        assert_eq!(a, v(&["add", "p.hitos", "task", "X", "--duracion", "3d", "--bajo", "F1", "--costo-fijo", "5", "--pred", "T1"]));
        let a = normalize(v(&["resource", "absence", "p.hitos", "ana", "--from", "2027-01-01", "--to", "2027-01-05"]));
        assert_eq!(a, v(&["resource", "ausencia", "p.hitos", "ana", "--desde", "2027-01-01", "--hasta", "2027-01-05"]));
        // Spanish names stay the same; values are not touched.
        let a = normalize(v(&["link", "p.hitos", "A", "B", "--tipo", "SS", "--desfase", "-1d"]));
        assert_eq!(a, v(&["link", "p.hitos", "A", "B", "--tipo", "SS", "--desfase", "-1d"]));
        assert_eq!(normalize(v(&["share", "p", "--without", "costs", "--all"])), v(&["share", "p", "--sin", "costs", "--todo"]));
        // Each alias points to an internal name different from the alias itself.
        for (en, es) in FLAG_ALIASES {
            assert_ne!(en, es);
            assert!(!FLAG_ALIASES.iter().any(|(e2, _)| e2 == es), "{es}");
        }
    }
}
