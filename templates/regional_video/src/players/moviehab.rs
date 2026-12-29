// SPDX-License-Identifier: Apache-2.0
//! Moviehab and MoviehabNet share a player layout, never a grant. Only
//! the host may establish the context for an explicitly listed second GET.
use super::{
    MOVIEHAB, MOVIEHAB_ASIA, Player, declarations,
    html::SAFE,
    literal::{Entry, Layout},
    page_scope, renditions,
};
use crate::{
    episode, routing,
    web::{self, Result, Row, field, rows},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};

pub use super::CONTEXT;

pub fn handles(site: Player) -> bool {
    [MOVIEHAB, MOVIEHAB_ASIA].contains(&site)
}

// Upstream interprets the source and caption paths at the player's root.
// Keep each literal path segment. In particular, do not normalize away a
// traversal or turn a query, protocol-relative URL or fragment into an ID.
fn local(site: Player, value: &str) -> Option<&str> {
    let value = if let Some(rest) = value.strip_prefix(site.origin) {
        if !rest.starts_with('/') {
            return None;
        }
        rest
    } else {
        value
    };
    let path = value.strip_prefix('/').unwrap_or(value);
    (path.len() <= 256
        && !renditions::blocked(path)
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        }))
    .then_some(path)
}

fn manifest(site: Player, target: &str) -> Option<String> {
    if !target.starts_with('/') && !target.strip_prefix(site.origin)?.starts_with('/') {
        return None;
    }
    let path = local(site, target)?;
    path.ends_with(".m3u8")
        .then(|| format!("{}/{path}", site.origin))
}

fn quoted(value: &str) -> Option<&str> {
    let value = value.trim();
    let mark = value.chars().next().filter(|&c| matches!(c, '\'' | '"'))?;
    value
        .strip_prefix(mark)?
        .strip_suffix(mark)
        .filter(|s| !s.contains(mark))
}

// Only the one literal src assignment to this player's single track.
// A script mentioning an unrelated image, iframe or video is not a caption.
fn assignment(script: &str) -> Option<&str> {
    let text = script.trim().strip_suffix(';').unwrap_or(script.trim());
    let (target, args) = text.strip_prefix("$(")?.split_once(").attr(")?;
    if !matches!(
        quoted(target)?,
        "#player track" | "video#player track" | "#player > track"
    ) {
        return None;
    }
    let (name, value) = args.strip_suffix(')')?.split_once(',')?;
    if quoted(name)? != "src" {
        return None;
    }
    quoted(value)
}

fn controls(body: &str, tag: &str) -> Result<Vec<Row>> {
    let pattern = format!(
        "video#player > {tag}{SAFE}:not([data-premium]):not([data-locked]):not([data-password]):not(.trailer)"
    );
    let entries = rows(
        body,
        &pattern,
        &[
            ("", "src"),
            ("", "type"),
            ("", "label"),
            ("", "res"),
            ("", "lang"),
            ("", "srclang"),
            ("", "kind"),
            ("", "data-quality"),
        ],
        65,
    )?;
    if entries.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    Ok(entries)
}

fn append(
    model: &renditions::Player<'_>,
    scope: &mut episode::Coordinates,
    output: &mut Vec<Track>,
    row: &Row,
    url: &str,
    caption: bool,
) -> Result<()> {
    let entry = Entry::listed(&[
        ("file", Some(url)),
        ("type", field(row, 1)),
        ("label", field(row, 2)),
        ("res", field(row, 3).or_else(|| field(row, 7))),
        ("lang", field(row, 4)),
        ("srclang", field(row, 5)),
        ("kind", field(row, 6).or(caption.then_some("subtitles"))),
    ]);
    if let Some(track) = model.track(&entry, caption)
        && renditions::same_item(scope, &entry, &track)?
        && !output.iter().any(|old| old.key == track.key)
    {
        if output.len() == 64 {
            return Err(Failure::InvalidResponse);
        }
        output.push(track);
    }
    Ok(())
}

pub fn listed(
    site: Player,
    page: &str,
    body: &str,
    redirect: impl FnOnce(&str) -> Result<String>,
) -> Result<Vec<Track>> {
    if !handles(site) || site.asset(page).is_none() {
        return Err(Failure::Permission);
    }
    let mut scope = page_scope(body)?;
    if rows(body, "video#player", &[("", "id")], 2)?.len() != 1 {
        return Err(Failure::Unavailable);
    }
    let exclude = concat!(
        "template #player,noscript #player,[hidden] #player,[aria-hidden=true] #player,",
        "[data-drm] #player,[data-key] #player,[data-license] #player,[data-token] #player,",
        "[data-protected] #player,[data-encrypted] #player,[data-headers] #player,",
        "[data-private] #player,[data-premium] #player,.ad #player,.premium #player,",
        ".trailer #player,.preview #player"
    );
    if !rows(body, exclude, &[("", "id")], 1)?.is_empty()
        || rows(
            body,
            &format!("video#player{SAFE}:not(.trailer):not([data-premium]):not([data-locked])"),
            &[("", "id")],
            1,
        )?
        .is_empty()
    {
        return Err(Failure::Unavailable);
    }

    // Filter all sources against the selected page first. If the page omits
    // the episode, two conflicting file names must not select the first row.
    let model = renditions::Player {
        origin: site.origin,
        name: site.name,
        layout: Layout::Jw,
        scope,
        fallback_height: None,
    };
    let mut tracks = Vec::new();
    let sources = controls(body, "source")?;
    let mut choices = Vec::new();
    for row in &sources {
        let Some(path) = field(row, 0).and_then(|s| local(site, s)) else {
            continue;
        };
        let url = format!("{}/{path}", site.origin);
        if path.ends_with(".m3u8") {
            append(&model, &mut scope, &mut tracks, row, &url, false)?;
        } else if url != page
            && web::route(path).is_ok()
            && path.rsplit('/').next().is_some_and(routing::public_id)
            && field(row, 1).is_none_or(|kind| {
                matches!(
                    kind.to_ascii_lowercase().as_str(),
                    "application/vnd.apple.mpegurl" | "application/x-mpegurl" | "hls" | "m3u8"
                )
            })
            && field(row, 2).is_none_or(|s| !renditions::blocked(s) && episode::agrees(scope, &[s]))
            && !choices.contains(&(url.clone(), row))
        {
            choices.push((url, row));
        }
    }
    if tracks.is_empty() {
        // Do not probe a list of alternatives, or navigate at all if the
        // selected player already supplied a clear manifest.
        let [(url, row)] = choices.as_slice() else {
            return Err(Failure::Unavailable);
        };
        let target = redirect(url)?;
        let playlist = manifest(site, &target).ok_or(Failure::Permission)?;
        append(&model, &mut scope, &mut tracks, row, &playlist, false)?;
        if tracks.is_empty() {
            return Err(Failure::Unavailable);
        }
    }

    let captions = controls(body, "track")?;
    for row in &captions {
        let scripts;
        let src = if let Some(value) = field(row, 0) {
            value
        } else if captions.len() == 1
            && rows(body, "video#player track", &[("", "kind")], 2)?.len() == 1
        {
            scripts = declarations(body)?;
            let mut entries = scripts
                .iter()
                .filter_map(|entry| assignment(field(entry, 0)?));
            let Some(value) = entries.next() else {
                continue;
            };
            if entries.next().is_some() {
                continue;
            }
            value
        } else {
            continue;
        };
        let Some(path) = local(site, src) else {
            continue;
        };
        append(
            &model,
            &mut scope,
            &mut tracks,
            row,
            &format!("{}/{path}", site.origin),
            true,
        )?;
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_does_not_share_the_other_moviehab_grant() {
        let path = "/files/River09/index.m3u8";
        assert_eq!(
            manifest(MOVIEHAB, path).as_deref(),
            Some("https://play.moviehab.com/files/River09/index.m3u8")
        );
        for denied in [
            "https://play.moviehab.asia/video.m3u8",
            "https://play.moviehab.com.evil.test/x.m3u8",
            "//other.test/file.m3u8",
            "/../../blocked.m3u8",
            "/premium/video.m3u8",
            "/index.m3u8?token=private",
            "/media/preview.m3u8",
            "/media/clip.mp4",
        ] {
            assert!(manifest(MOVIEHAB, denied).is_none());
        }
    }

    #[test]
    fn static_caption_binding_cannot_select_another_player() {
        assert_eq!(
            assignment("$('#player track').attr('src', 'cc/en.vtt');"),
            Some("cc/en.vtt")
        );
        assert!(assignment("$('#advert track').attr('src', 'cc/en.vtt');").is_none());
        assert!(assignment("$('#player track').attr('src', value);").is_none());
        assert!(assignment("$('#player track').attr('src', 'en.vtt'); other();").is_none());
    }
}
