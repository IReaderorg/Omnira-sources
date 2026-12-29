// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent handling of the visible MultiCloud view and watch controls.
//! Only literal clear media goes to the player. Each other file service
//! remains a separate destination and needs its own review.
use super::{Collection, Entry, SAFE, View, absolute, evidence, excluded, field, rows};
use crate::reference::cloud_link;
use omnira_regional_video::{episode, web::Result};
use omnira_source_sdk::capabilities::Failure;

fn public_view(page: &str, body: &str, items: &mut Collection) -> Result<()> {
    let (origin, id) = page.split_once("/view/").ok_or(Failure::Permission)?;
    let selector = format!("a[href]{SAFE}:not(.premium-btn)");
    for row in rows(
        body,
        &selector,
        &[("", "href"), ("", ""), ("", "title"), ("", "type")],
        96,
    )? {
        let Some(title) = evidence(field(&row, 1).unwrap_or_default(), field(&row, 2)) else {
            continue;
        };
        if title.to_ascii_lowercase().contains("instant")
            || field(&row, 2).is_some_and(|s| s.to_ascii_lowercase().contains("instant"))
        {
            continue;
        }
        let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
            continue;
        };
        if url.contains('?') {
            continue;
        }
        let Some((host, path)) = url.strip_prefix("https://").and_then(|v| v.split_once('/'))
        else {
            continue;
        };
        let (file, next) = match host {
            "multicloudlinks.com"
                if origin == "https://multicloudlinks.com"
                    && path.strip_prefix("watch/") == Some(id)
                    && cloud_link(origin, &url).is_some() =>
            {
                (None, Some(View::Servers))
            }
            "video-downloads.googleusercontent.com" | "r2.cloudflarestorage.com" => {
                (Some("Direct"), None)
            }
            "vikingfile.com" if origin == "https://multicloudlinks.com" => (None, None),
            // The service registry, not this prefilter, must still approve
            // the exact origin and public item before any offer is emitted.
            _ if host.starts_with("hubcloud.")
                || host.starts_with("gdlink.")
                || host.starts_with("gdflix.")
                || host.contains(".gdflix.") =>
            {
                (None, None)
            }
            _ => continue,
        };
        items.options.push(Entry {
            url,
            text: title,
            file,
            next,
            mime: field(&row, 3).map(str::to_owned),
            language: None,
        });
    }
    Ok(())
}

// The public watch player names two optional sources. Accept only a single
// literal HTTPS value in a complete declaration. No code execution, dynamic
// concatenation, decoder, signed query, alternate origin or hidden exchange.
fn declared(statement: &str) -> Option<(&'static str, &str)> {
    let statement = statement.trim().strip_prefix("const ")?;
    let (name, value) = statement.split_once('=')?;
    let label = match name.trim() {
        "streamSrc1" => "Stream 1",
        "streamSrc2" => "Stream 2",
        _ => return None,
    };
    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    if !value.starts_with("https://")
        || value.contains(['?', '#', '"', '\'', '\\', '%', '@', '<', '>'])
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
        || value.len() > 2048
        || excluded(value)
    {
        return None;
    }
    Some((label, value))
}

fn public_watch(page: &str, body: &str, items: &mut Collection) -> Result<()> {
    // Restrict subtitles and alternative sources to one visible player.
    if rows(body, "video", &[("", "id")], 2)?.len() != 1
        || rows(body, &format!("video{SAFE}"), &[("", "id")], 2)?.len() != 1
    {
        return Err(Failure::Unavailable);
    }
    let supplied = &[
        ("", "src"),
        ("", "label"),
        ("", "type"),
        ("", "res"),
        ("", "size"),
    ];
    let mut files = rows(body, "video[src]", supplied, 1)?;
    files.extend(rows(
        body,
        &format!("video source[src]{SAFE}"),
        supplied,
        48,
    )?);
    for row in files {
        let text = field(&row, 1).unwrap_or_default();
        if excluded(text) || text.len() > 128 {
            continue;
        }
        let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
            continue;
        };
        let size = field(&row, 3)
            .or_else(|| field(&row, 4))
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| (1..=65536).contains(v));
        items.options.push(Entry {
            url,
            text: size.map_or_else(|| text.to_owned(), |h| format!("{h}p {text}")),
            file: Some("Direct"),
            next: None,
            mime: field(&row, 2).map(str::to_owned),
            language: None,
        });
    }
    let selectors = format!("script:not([src]):not([nonce]){SAFE}");
    let mut slots: [Option<String>; 2] = [None, None];
    let mut ambiguous = [false; 2];
    for row in rows(body, &selectors, &[("", "")], 16)? {
        let Some(block) = field(&row, 0).filter(|s| s.len() <= 8192) else {
            continue;
        };
        if block.contains("/*") || block.contains("// ") || block.contains('\\') {
            continue;
        }
        for statement in block.split(';').take(64) {
            let Some((label, value)) = declared(statement) else {
                continue;
            };
            let Some(url) = absolute(page, value) else {
                continue;
            };
            let slot = usize::from(label == "Stream 2");
            if slots[slot].as_ref().is_some_and(|known| known != &url) {
                ambiguous[slot] = true;
            } else {
                slots[slot] = Some(url);
            }
        }
    }
    for (i, value) in slots.into_iter().enumerate() {
        if let Some(url) = value
            && !ambiguous[i]
        {
            let label = ["Stream 1", "Stream 2"][i];
            items.options.push(Entry {
                url,
                text: String::new(),
                file: Some(label),
                next: None,
                mime: None,
                language: None,
            });
        }
    }
    let selector = format!("video track[srclang][src]{SAFE}");
    for row in rows(
        body,
        &selector,
        &[("", "src"), ("", "kind"), ("", "srclang"), ("", "type")],
        16,
    )? {
        if !matches!(field(&row, 1), None | Some("subtitles" | "captions")) {
            continue;
        }
        let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
            continue;
        };
        items.options.push(Entry {
            url,
            text: String::new(),
            file: Some("Caption"),
            next: None,
            mime: field(&row, 3).map(str::to_owned),
            language: field(&row, 2).map(str::to_owned),
        });
    }
    Ok(())
}

pub(super) fn controls(view: View, page: &str, body: &str) -> Result<Collection> {
    let locked = concat!(
        "form input[type=password],form[data-premium],video[data-protected],video[data-key],",
        "video[data-drm],video[data-license],video[data-encrypted],video[data-headers],",
        "video[data-cookie],video[data-referer],.paywall,form[action*='verify']"
    );
    if !rows(body, locked, &[("", "id")], 1)?.is_empty() {
        return Err(Failure::Permission);
    }
    let mut items = Collection {
        name: String::new(),
        options: Vec::new(),
    };
    for row in rows(
        body,
        "div.file-icon-name, .file-name, title",
        &[("", "")],
        4,
    )? {
        let Some(title) = field(&row, 0) else {
            continue;
        };
        if excluded(title) {
            return Err(Failure::Permission);
        }
        if title.len() > 512 {
            return Err(Failure::InvalidResponse);
        }
        // Keep the original title and any more specific episode evidence
        // from the listed file. A later title cannot replace the selection.
        let scope = episode::explicit(&items.name).ok_or(Failure::Stale)?;
        episode::include(scope, title).ok_or(Failure::Stale)?;
        if !items.name.contains(title) {
            if !items.name.is_empty() {
                items.name.push(' ');
            }
            items.name.push_str(title);
        }
    }
    if page.starts_with("https://multicloudlinks.com/watch/") {
        public_watch(page, body, &mut items)?;
    } else if view == View::Entry {
        public_view(page, body, &mut items)?;
    } else {
        return Err(Failure::Permission);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_advertised_literal_watch_sources() {
        assert_eq!(
            declared(r#"const streamSrc1 = "https://a.example.org/quiet.mp4""#),
            Some(("Stream 1", "https://a.example.org/quiet.mp4"))
        );
        for invalid in [
            r#"const streamSrc3 = "https://a.example.org/movie.mp4""#,
            r#"const streamSrc2 = "https://a.example.org/movie.mp4?private=1""#,
            r#"const streamSrc1 = "https://a.example.org/" + value"#,
            r#"const streamSrc1 = fetch("https://a.example.org/movie.mp4")"#,
            r#"const streamSrc1 = "https://a.example.org/sample.mp4""#,
            r#"// const streamSrc1 = "https://a.example.org/movie.mp4""#,
        ] {
            assert_eq!(declared(invalid), None);
        }
    }
}
