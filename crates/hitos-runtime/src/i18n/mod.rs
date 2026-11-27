// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Runtime texts in English, Spanish and German.
//!
//! Runtime keys start with `rt.`; the tables are in `catalog.rs`. `catalog()` joins
//! the core's with the runtime's: the CLI can also join its own with `tables()`.
//!
//! Two distinct languages:
//! - `Runtime::lang`, the people's: `hitos run` lines, notes, errors, MCP results.
//!   `connectors.json` → `"lang"`; else `HITOS_LANG`; else English. The CLI overrides it.
//! - `Runtime::agent_lang`, that of agent instructions: `"agentLang"` or `"lang"` from
//!   `connectors.json` (or `"lang"` in an agent's configuration); else English. Never `HITOS_LANG`.

mod catalog;

pub use catalog::TABLES;
pub use hitos_core::{Lang, Msg};

use hitos_core::i18n::{core_tables, Catalog, E};
use std::sync::OnceLock;

/// Core and runtime tables, to join with another crate's.
pub fn tables() -> Vec<&'static [E]> {
    core_tables().iter().copied().chain(TABLES.iter().copied()).collect()
}

/// Core catalog plus the runtime's.
pub fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| Catalog::new(&tables()))
}

/// Translates a message with the runtime catalog (which includes the core's).
pub fn tr(lang: Lang, m: &Msg) -> String {
    m.render_with(lang, catalog())
}

/// Language from `HITOS_LANG`, if it is one of the three.
pub fn env_lang() -> Option<Lang> {
    std::env::var("HITOS_LANG").ok().and_then(|v| Lang::parse(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hitos_core::msg;

    #[test]
    fn catalogo_completo() {
        let errors = hitos_core::i18n::check_tables(&tables());
        assert!(errors.is_empty(), "{}", errors.join("\n"));
        assert!(TABLES.iter().flat_map(|t| t.iter()).all(|e| e.0.starts_with("rt.")));
    }

    #[test]
    fn claves_usadas_existen() {
        let missing = hitos_core::i18n::missing_keys_in_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"), catalog());
        assert!(missing.is_empty(), "missing keys:\n{}", missing.join("\n"));
    }

    #[test]
    fn mensajes_en_tres_idiomas() {
        let m = msg!("rt.pass.retry", run = "abc", n = 1, max = 3, minutes = 1, error = msg!("rt.connector.no_type"));
        assert_eq!(tr(Lang::En, &m), "abc failed (attempt 1 of 3), retrying in 1 min: connector without type");
        assert_eq!(tr(Lang::Es, &m), "abc falló (intento 1 de 3), se reintenta en 1 min: conector sin tipo");
        assert_eq!(tr(Lang::De, &m), "abc fehlgeschlagen (Versuch 1 von 3), neuer Versuch in 1 min: Konnektor ohne Typ");
        let t = msg!("rt.trigger.paused", by = "ana");
        assert_eq!(tr(Lang::EnUs, &t), "paused by ana");
        assert_eq!(tr(Lang::De, &t), "pausiert von ana");
        // Core keys are also translated with this catalog.
        assert_eq!(tr(Lang::De, &msg!("diag.duplicate_id", id = "A")), "Doppelte ID: A");
    }
}
