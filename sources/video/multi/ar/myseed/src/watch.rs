// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, content::Item, sites};
use omnira_regional_video::web::{self, Result, Web, field};
use omnira_source_sdk::capabilities::Failure;

// This legacy route serves an HTML post even though its name ends in .mp4.
// A numeric file on another media origin does not have that meaning.
fn post_page(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let path = lower.strip_prefix(Registration::BASE).unwrap_or(&lower);
    let path = path
        .strip_prefix(":443/")
        .or_else(|| path.strip_prefix('/'));
    path.and_then(|p| p.strip_prefix("video/"))
        .and_then(|p| p.strip_suffix(".mp4"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
}

pub fn selected(body: &str, item: &Item) -> Result<Vec<web::Row>> {
    for row in web::rows(body, "h1,title", &[("", "")], 4)? {
        if let Some(title) = field(&row, 0) {
            if arabic::blocked(title) {
                return Err(Failure::Permission);
            }
            if title.to_ascii_lowercase().starts_with("404") || title.contains("الصفحة غير موجودة")
            {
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
        "{}:not([aria-disabled='true']):not([data-auth]):not([data-premium])\
         :not([data-locked]):not([data-secure-url]):not([data-token]):not([data-protected])\
         :not([data-signed]):not([data-expiry]):not([data-expires]):not([data-expires-at]):not([expires])",
        arabic::PUBLIC,
    );
    let fields = &[
        ("", "src"),
        ("", "data-url"),
        ("", "data-file"),
        ("", "label"),
        ("", "data-quality"),
        ("", "size"),
        ("", "type"),
        ("", "srclang"),
        ("", "kind"),
        ("", ""),
        ("", "data-link"),
        ("", "data-src"),
        ("", "data-video"),
        ("", "data-embed"),
        ("", "data-player"),
        ("", "data-source"),
        ("", "data-href"),
        ("", "href"),
        ("", "data-server"),
        ("", "data-qu"),
        ("", "res"),
        ("", "disabled"),
        ("", "data-download"),
        ("", "aria-hidden"),
    ];
    // A source belongs to the one unambiguous, visible player. Never
    // detach it from a protected parent by projecting source[src] alone.
    let player =
        format!("video{safe}:not([disabled]):not([data-download]):not([aria-hidden=true])");
    let mut rows = Vec::new();
    let player_count = web::rows(body, "video", &[("", "id")], 2)?.len();
    if player_count != 0 {
        if player_count != 1 || web::rows(body, &player, &[("", "id")], 2)?.len() != 1 {
            return Err(Failure::Unavailable);
        }
        rows = sites::player_rows(
            body,
            &format!("video[src],video source[src]{safe}"),
            fields,
            64,
        )?;
        rows.extend(sites::player_rows(
            body,
            &format!("video track[src][srclang]{safe}"),
            fields,
            64,
        )?);
    }
    for marker in ["data-server", "data-quality"] {
        let selector = format!("[{marker}]:not(video):not(source):not(track):not(iframe){safe}");
        rows.extend(sites::player_rows(body, &selector, fields, 64)?);
    }
    let mut files = Vec::new();
    for row in rows {
        if row[21..23].iter().any(Option::is_some)
            || field(&row, 23).is_some_and(|v| v.eq_ignore_ascii_case("true"))
        {
            continue;
        }
        // A server ID is normally opaque. Only a literal URL can be a
        // destination, and it must agree with any other URL on this control.
        let server = field(&row, 18).filter(|v| v.starts_with('/') || v.contains("://"));
        let mut candidates = (0..3)
            .chain(10..18)
            .filter_map(|i| field(&row, i))
            .chain(server);
        let Some(value) = candidates.next() else {
            continue;
        };
        if candidates.any(|other| other != value)
            || post_page(value)
            || !value.starts_with("https://") && !value.starts_with('/')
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
        if arabic::blocked(name)
            || name.contains("تحميل")
            || name.to_ascii_lowercase().contains("download")
        {
            continue;
        }
        if [name, value.rsplit('/').next().unwrap_or_default()]
            .into_iter()
            .any(|label| {
                arabic::episode(label).is_some_and(|n| item.episode != Some(n))
                    || arabic::season(label).is_some_and(|n| item.season != Some(n))
            })
        {
            continue;
        }
        let quality = [3, 4, 5, 19, 20]
            .into_iter()
            .find_map(|i| field(&row, i))
            .unwrap_or(name);
        let quality =
            arabic::digits(quality).map_or_else(|| quality.to_owned(), |n| format!("{n}p"));
        let mime = field(&row, 6)
            .filter(|v| field(&row, 0).is_some() || !v.eq_ignore_ascii_case("button"));
        files.push(vec![
            Some(value.to_owned()),
            Some(quality),
            None,
            mime.map(str::to_owned),
            language.map(str::to_owned),
        ]);
    }
    if files.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(files)
}
