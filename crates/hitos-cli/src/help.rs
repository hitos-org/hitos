// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! In-app help: the quick guide (`docs/guia-rapida.md` and its translations), embedded in the
//! executable and converted to HTML. Only the simple Markdown those guides use: headings, paragraphs, lists,
//! tables, `code` and **bold**.

use hitos_core::Lang;

const ES: &str = include_str!("../../../docs/guia-rapida.md");
const EN: &str = include_str!("../../../docs/quick-guide.md");
const DE: &str = include_str!("../../../docs/schnellstart.md");

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// One line of text: `code` and **bold**, escaped.
fn inline(s: &str) -> String {
    let mut out = String::new();
    for (k, part) in s.split('`').enumerate() {
        if k % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", esc(part)));
            continue;
        }
        for (j, b) in esc(part).split("**").enumerate() {
            if j % 2 == 1 {
                out.push_str(&format!("<b>{b}</b>"));
            } else {
                out.push_str(b);
            }
        }
    }
    out
}

pub fn markdown(md: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = md.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i].trim_end();
        if l.is_empty() {
            i += 1;
        } else if let Some(h) = l.strip_prefix("### ") {
            out.push_str(&format!("<h3>{}</h3>\n", inline(h)));
            i += 1;
        } else if let Some(h) = l.strip_prefix("## ") {
            out.push_str(&format!("<h2>{}</h2>\n", inline(h)));
            i += 1;
        } else if let Some(h) = l.strip_prefix("# ") {
            out.push_str(&format!("<h1>{}</h1>\n", inline(h)));
            i += 1;
        } else if l.starts_with("- ") {
            out.push_str("<ul>");
            while i < lines.len() && lines[i].starts_with("- ") {
                out.push_str(&format!("<li>{}</li>", inline(&lines[i][2..])));
                i += 1;
            }
            out.push_str("</ul>\n");
        } else if l.starts_with('|') {
            let mut rows = vec![];
            while i < lines.len() && lines[i].starts_with('|') {
                let cells: Vec<String> = lines[i].trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
                if !cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':')) {
                    rows.push(cells);
                }
                i += 1;
            }
            out.push_str("<table>");
            for (k, r) in rows.iter().enumerate() {
                let tag = if k == 0 { "th" } else { "td" };
                out.push_str("<tr>");
                for c in r {
                    out.push_str(&format!("<{tag}>{}</{tag}>", inline(c)));
                }
                out.push_str("</tr>");
            }
            out.push_str("</table>\n");
        } else {
            let mut p = vec![];
            while i < lines.len() && !lines[i].trim().is_empty() && !lines[i].starts_with('#') && !lines[i].starts_with("- ") && !lines[i].starts_with('|') {
                p.push(lines[i].trim());
                i += 1;
            }
            out.push_str(&format!("<p>{}</p>\n", inline(&p.join(" "))));
        }
    }
    out
}

/// Help page in the requested language.
pub fn page(l: Lang) -> String {
    let md = match l {
        Lang::Es => ES,
        Lang::De => DE,
        _ => EN,
    };
    format!(
        r#"<!doctype html><html lang="{}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Hitos</title><style>
:root{{--bg:#f6f7f9;--panel:#fff;--ink:#1c2430;--muted:#5d6878;--line:#dde2e8;--accent:#1f6feb;color-scheme:light}}
@media (prefers-color-scheme:dark){{:root{{--bg:#12161c;--panel:#1b2129;--ink:#e6ebf1;--muted:#9aa6b4;--line:#2c3540;--accent:#5b9bff;color-scheme:dark}}}}
body{{margin:0;background:var(--bg);color:var(--ink);font:15px/1.55 system-ui,-apple-system,"Segoe UI",sans-serif}}
main{{max-width:820px;margin:0 auto;padding:28px 16px 48px}}
h1{{font-size:26px;margin:0 0 12px}}h2{{font-size:18px;margin:28px 0 8px}}p,li{{max-width:72ch}}
table{{border-collapse:collapse;width:100%;background:var(--panel);font-size:14px}}th,td{{border:1px solid var(--line);padding:6px 10px;text-align:left;vertical-align:top}}th{{color:var(--muted);font-weight:600}}
code{{background:var(--panel);border:1px solid var(--line);border-radius:4px;padding:0 4px;font-size:13px}}
footer{{margin-top:32px;color:var(--muted);font-size:13px}}
</style></head><body><main>{}<footer>Hitos {} · © 2026 Henry Rasenack · BUSL-1.1</footer></main></body></html>"#,
        l.code(),
        markdown(md),
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_sencillo() {
        let h = markdown("# T\n\nUn **plan** con `x<y`.\n\n- a\n- b\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n");
        assert!(h.contains("<h1>T</h1>"));
        assert!(h.contains("<b>plan</b>"));
        assert!(h.contains("<code>x&lt;y</code>"));
        assert!(h.contains("<ul><li>a</li><li>b</li></ul>"));
        assert!(h.contains("<tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr>"));
        // The three guides convert without leftover Markdown.
        for l in [Lang::Es, Lang::En, Lang::De] {
            assert!(!page(l).contains("**"));
        }
    }
}
