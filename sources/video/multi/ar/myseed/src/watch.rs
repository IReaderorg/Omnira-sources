// SPDX-License-Identifier: Apache-2.0
use crate::{arabic, content::Item};
use omnira_regional_video::web::{self, Result, field};
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};

pub fn selected(page: &str, body: &str, item: &Item, links: &mut Links) -> Result<()> {
    for row in web::rows(body, "h1,title", &[("", "")], 4)? {
        if let Some(title) = field(&row, 0) {
            if arabic::blocked(title) {
                return Err(Failure::Permission);
            }
            if title.to_ascii_lowercase().starts_with("404") || title.contains("الصفحة غير موجودة") {
                return Err(Failure::Unavailable);
            }
            let named = arabic::episode(title);
            if named.is_some() && named != item.episode {
                return Err(Failure::Stale);
            }
            arabic::compatible(item.season, arabic::season(title))?;
        }
    }

    let safe = format!(
        "{}:not([disabled]):not([aria-disabled='true']):not([data-auth]):not([data-premium])",
        arabic::PUBLIC,
    );
    let fields = &[
        ("", "src"), ("", "data-url"), ("", "data-file"), ("", "label"),
        ("", "data-quality"), ("", "size"), ("", "type"), ("", "srclang"),
        ("", "kind"), ("", ""),
    ];
    // A source belongs to the one unambiguous, visible player. Never
    // detach it from a protected parent by projecting source[src] alone.
    let player = format!("video{safe}");
    let mut rows = Vec::new();
    let player_count = web::rows(body, "video", &[("", "id")], 2)?.len();
    if player_count != 0 {
        if player_count != 1
            || web::rows(body, &player, &[("", "id")], 2)?.len() != 1
        {
            return Err(Failure::Unavailable);
        }
        let html5 = format!("video[src],video source[src]{safe},video track[src][srclang]{safe}");
        rows = web::rows(body, &html5, fields, 64)?;
    }
    for marker in ["data-server", "data-quality"] {
        let selector = format!("[{marker}][data-url]{safe},[{marker}][data-file]{safe}");
        rows.extend(web::rows(body, &selector, fields, 64)?);
    }
    let mut files = Vec::new();
    for row in rows {
        let mut candidates = (0..3).filter_map(|i| field(&row, i));
        let Some(value) = candidates.next() else { continue };
        if candidates.any(|other| other != value) || !value.starts_with("https://")
            && !value.starts_with('/')
        {
            continue;
        }
        let language = field(&row, 7);
        if language.is_some()
            && (!matches!(field(&row, 8), None | Some("subtitles" | "captions"))
                || !value.ends_with(".vtt") && !value.ends_with(".srt"))
        {
            continue;
        }
        let name = field(&row, 9).unwrap_or_default();
        if arabic::blocked(name) || name.contains("تحميل") || name.to_ascii_lowercase().contains("download") {
            continue;
        }
        if [name, value.rsplit('/').next().unwrap_or_default()].into_iter().any(|label| {
            arabic::episode(label).is_some_and(|n| item.episode != Some(n))
                || arabic::season(label).is_some_and(|n| item.season != Some(n))
        }) {
            continue;
        }
        let quality = [3, 4, 5].into_iter().find_map(|i| field(&row, i)).unwrap_or(name);
        let quality = arabic::digits(quality).map_or_else(|| quality.to_owned(), |n| format!("{n}p"));
        let mime = field(&row, 6)
            .filter(|v| field(&row, 0).is_some() || !v.eq_ignore_ascii_case("button"));
        files.push(vec![
            Some(value.to_owned()), Some(quality), None, mime.map(str::to_owned),
            language.map(str::to_owned),
        ]);
    }
    if !arabic::collect(page, &files, links)? {
        return Err(Failure::Unavailable);
    }
    Ok(())
}
