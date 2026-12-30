// SPDX-License-Identifier: GPL-3.0-or-later
//! Multi2's exact HubCDN registration and public server page. A visible
//! link on HubCloud creates a separate choice, never an automatic visit.
use super::{
    Collection, Entry, Family, Result, SAFE, absolute, episode, evidence, field, reviewable, rows,
    title,
};
use omnira_regional_video::{players, routing};
use omnira_source_sdk::capabilities::Failure;

// When a hidden subtree duplicates a normal anchor, skip the ambiguous
// target as well. Do not use invisible links as evidence for a request.
pub(super) fn hidden(body: &str, tag: &str, attribute: &'static str) -> Result<Vec<String>> {
    let pattern = [
        "template",
        "noscript",
        "[hidden]",
        "[aria-hidden=true]",
        ".ad",
        ".trailer",
        ".preview",
        ".premium",
        "[data-drm]",
        "[data-encrypted]",
        "[data-key]",
        "[data-headers]",
        "[data-referer]",
        "[data-license]",
        "[data-cookie]",
        "[data-premium]",
        "[data-private]",
        "[data-protected]",
        "[data-locked]",
    ]
    .map(|parent| format!("{parent} {tag}"))
    .join(",");
    let entries = rows(body, &pattern, &[("", attribute)], 129)?;
    if entries.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    Ok(entries
        .iter()
        .filter_map(|r| field(r, 0).map(str::to_owned))
        .collect())
}

pub(super) fn offers(page: &str, body: &str, out: &mut Collection) -> Result<()> {
    if !body.contains("https://hubcdn.club/") {
        return Ok(());
    }
    let hidden = hidden(body, "a", "href")?;
    let selector = format!(
        "a[href^='https://hubcdn.club/']{SAFE}:not([data-private]):not([data-protected]):not([data-premium])"
    );
    for row in rows(
        body,
        &selector,
        &[("", "href"), ("", ""), ("", "title")],
        128,
    )? {
        let Some(raw) = field(&row, 0) else { continue };
        let Some(url) = absolute(page, raw) else {
            continue;
        };
        let Some(text) = evidence(field(&row, 1).unwrap_or_default(), field(&row, 2)) else {
            continue;
        };
        if hidden.iter().any(|s| s == raw)
            || text.is_empty()
            || !reviewable(&text.to_ascii_lowercase())
            || routing::relay_link("https://hubcdn.club", &url).is_none()
        {
            continue;
        }
        out.options.push(Entry {
            url,
            text,
            file: None,
            next: None,
            mime: None,
            language: None,
        });
    }
    Ok(())
}

pub(super) fn listed(page: &str, body: &str) -> Result<Collection> {
    let heading = title(Family::Hub, body)?;
    let scope = players::page_scope(body)?;
    let position = episode::include(scope, &heading).ok_or(Failure::Stale)?;
    let mut name = heading;
    if episode::explicit(&name) != Some(position) {
        // Include actual title evidence without inventing a file or episode.
        name.push(' ');
        name.push_str(&super::heading_evidence(body)?);
    }
    let mut out = Collection {
        name,
        options: Vec::new(),
    };
    let count = rows(body, "video", &[("", "id")], 2)?.len();
    let mut selectors = vec![("a", "a", "href")];
    if count == 1 {
        selectors.extend([
            ("video", "video", "src"),
            ("video > source", "source", "src"),
            ("video > track", "track", "src"),
        ]);
    } else if count == 0 && rows(body, "audio,picture", &[("", "id")], 1)?.is_empty() {
        selectors.push(("source", "source", "src"));
    }
    for (selector, tag, attr) in selectors {
        let excluded = hidden(body, tag, attr)?;
        let pattern = format!(
            "{selector}[{attr}]{SAFE}:not([aria-hidden=true]):not([data-private]):not([data-protected]):not([data-premium]):not([data-locked])"
        );
        let entries = rows(
            body,
            &pattern,
            &[
                ("", attr),
                ("", "type"),
                ("", "label"),
                ("", "title"),
                ("", "srclang"),
                ("", "kind"),
                ("", "hreflang"),
                ("", "data-quality"),
                ("", "res"),
                ("", ""),
            ],
            129,
        )?;
        if entries.len() > 128 {
            return Err(Failure::InvalidResponse);
        }
        for row in entries {
            let Some(raw) = field(&row, 0) else { continue };
            if excluded.iter().any(|blocked| blocked == raw) {
                continue;
            }
            let Some(url) = absolute(page, raw) else {
                continue;
            };
            let label = if tag == "a" {
                field(&row, 9)
            } else {
                field(&row, 2)
            };
            let Some(mut text) = evidence(label.unwrap_or_default(), field(&row, 3)) else {
                continue;
            };
            if !reviewable(&text.to_ascii_lowercase())
                || !players::public_hint(&url)
                || url.contains('?')
                || (tag == "a" && text.is_empty())
            {
                continue;
            }
            if let Some(q) = field(&row, 7).or_else(|| field(&row, 8))
                && q.len() <= 4
                && q.bytes().all(|b| b.is_ascii_digit())
            {
                text.push_str(&format!(" {q}p"));
            }
            let lang = field(&row, 4).or_else(|| field(&row, 6));
            let label = if tag == "track" || lang.is_some() {
                if lang.is_none()
                    || !matches!(field(&row, 5), None | Some("captions" | "subtitles"))
                    || !url.ends_with(".vtt") && !url.ends_with(".srt")
                {
                    continue;
                }
                "Caption"
            } else if url.ends_with(".mp4") || url.ends_with(".m3u8") {
                "Direct"
            } else {
                continue;
            };
            out.options.push(Entry {
                url,
                text,
                file: Some(label),
                next: None,
                mime: field(&row, 1).map(str::to_owned),
                language: lang.map(str::to_owned),
            });
        }
    }
    Ok(out)
}
