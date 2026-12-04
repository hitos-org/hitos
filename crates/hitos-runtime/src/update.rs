// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Update check: asks hitos.org which version is the latest. It runs only when the user asks for it, and the
//! request carries nothing but the program's version in its User-Agent.

use hitos_core::i18n::Msg;
use hitos_core::msg;
use serde_json::{json, Value};
use std::time::Duration;

/// Where the website publishes the latest version: `{"version", "date", "download", "notes"}`.
pub const URL: &str = "https://hitos.org/version.json";

/// `"a.b.c"` as numbers (missing parts are 0).
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next().unwrap_or(Some(0))?, it.next().unwrap_or(Some(0))?))
}

/// Is `latest` a newer version than `installed`?
pub fn is_newer(latest: &str, installed: &str) -> bool {
    matches!((parse(latest), parse(installed)), (Some(a), Some(b)) if a > b)
}

/// Asks for the latest version. `installed` is this program's version. Returns
/// `{installed, latest, newer, date?, download, notes?}`.
pub fn check(installed: &str) -> Result<Value, Msg> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into();
    let mut r = agent.get(URL).header("User-Agent", &format!("Hitos/{installed}")).call().map_err(|e| msg!("rt.update.unreachable", error = e.to_string()))?;
    let status = r.status().as_u16();
    // The website answered but has no version to give: not a connection problem.
    if status != 200 {
        return Err(msg!("rt.update.bad_answer"));
    }
    let v: Value = serde_json::from_str(&r.body_mut().read_to_string().unwrap_or_default()).map_err(|_| msg!("rt.update.bad_answer"))?;
    let latest = v["version"].as_str().filter(|x| parse(x).is_some()).ok_or_else(|| msg!("rt.update.bad_answer"))?;
    // Only links to the website itself are followed.
    let own = |k: &str| v[k].as_str().filter(|u| u.starts_with("https://hitos.org/")).map(String::from);
    Ok(json!({
        "installed": installed,
        "latest": latest,
        "newer": is_newer(latest, installed),
        "date": v["date"].as_str(),
        "download": own("download").unwrap_or_else(|| "https://hitos.org/#download".into()),
        "notes": own("notes"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.1.4", "0.1.3"));
        assert!(is_newer("0.2", "0.1.9"));
        assert!(is_newer("1.0.0", "0.10.0"));
        assert!(!is_newer("0.1.3", "0.1.3"));
        assert!(!is_newer("0.1.2", "0.1.3"));
        assert!(!is_newer("x", "0.1.3"));
    }
}
