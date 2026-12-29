// SPDX-License-Identifier: GPL-3.0-or-later
use base64::{Engine as _, engine::general_purpose::STANDARD};
use bigbull_public::Players;
use film_controls::PASSIVE;
use omnira_regional_video::web::{Result, field, rows};
use omnira_source_sdk::templates::media::Edition;

// The upstream mirror selector carries a literal HTML frame as base64.
// Accept a single passive element. Never evaluate script or accept a URL
// from arbitrary decoded content.
pub(crate) fn frame(value: &str) -> Option<String> {
    if value.len() > 8192 {
        return None;
    }
    let raw = String::from_utf8(STANDARD.decode(value).ok()?).ok()?;
    let body = raw
        .trim()
        .strip_prefix("<iframe ")?
        .strip_suffix("</iframe>")?
        .trim_end()
        .strip_suffix('>')?;
    let lower = body.to_ascii_lowercase();
    if body.contains(['<', '>'])
        || body.chars().any(char::is_control)
        || [
            "srcdoc",
            "javascript:",
            " on",
            "data-key",
            "data-cookie",
            "data-referer",
            "data-drm",
            "data-encrypted",
            "data-headers",
            "data-license",
        ]
        .iter()
        .any(|s| lower.contains(s))
        || lower.matches("src=").count() != 1
    {
        return None;
    }
    Some(raw)
}

pub(crate) fn choices(body: &str, primary: &str) -> Result<Players> {
    let mut out = Players::default();
    let selector = format!("{primary} iframe[src]:not([srcdoc]){PASSIVE}");
    for row in rows(body, &selector, &[("", "src"), ("", "title")], 32)? {
        if let Some(link) = field(&row, 0) {
            out.push(link, field(&row, 1).unwrap_or(""), Edition::anime(), None);
        }
    }
    let selector = format!("select.mirror option[value]:not([disabled]){PASSIVE}");
    let mut html = String::new();
    for row in rows(body, &selector, &[("", "value")], 64)? {
        if let Some(fragment) = field(&row, 0).and_then(frame) {
            html.push_str(&fragment);
        }
    }
    if !html.is_empty() {
        for row in rows(
            &html,
            &format!("iframe[src]{PASSIVE}"),
            &[("", "src"), ("", "title")],
            64,
        )? {
            if let Some(link) = field(&row, 0) {
                out.push(link, field(&row, 1).unwrap_or(""), Edition::anime(), None);
            }
        }
    }
    Ok(out)
}
