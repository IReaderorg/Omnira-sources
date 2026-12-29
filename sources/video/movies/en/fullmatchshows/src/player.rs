// SPDX-License-Identifier: Apache-2.0
use super::{FullMatchShows as Site, excluded};
use crate::choices::Choices;
use omnira_regional_video::{
    media,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hasher},
};

pub(super) fn full(label: &str) -> bool {
    !excluded(label)
        && !label
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|s| {
                matches!(
                    s,
                    "half"
                        | "1st"
                        | "2nd"
                        | "ht"
                        | "highlights"
                        | "preview"
                        | "recap"
                        | "ads"
                        | "promo"
                        | "penalties"
                        | "part"
                        | "extras"
                        | "interview"
                        | "download"
                        | "login"
                        | "private"
                )
            })
}

fn plain(link: &str) -> bool {
    link.starts_with("https://")
        && link.len() <= 2048
        && !link.contains(['@', '?', '#', '%', '\\', '"', '\''])
        && !link.chars().any(|c| c.is_control() || c.is_whitespace())
        && link
            .strip_prefix("https://")
            .is_some_and(|v| !v.contains(':') && !v.split('/').any(|p| p == "." || p == ".."))
        && full(link)
}

// Accept one literal public player value. Do not run scripts, extract
// embedded credentials or infer media from arbitrary page strings.
fn playlist(script: &str) -> Option<String> {
    let call = script
        .trim()
        .trim_end_matches(';')
        .trim_end()
        .strip_prefix("pl.init(")?
        .strip_suffix(')')?
        .trim();
    let quote = call.chars().next().filter(|c| matches!(*c, '\'' | '"'))?;
    let raw = call.strip_prefix(quote)?.strip_suffix(quote)?;
    let link = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_owned()
    };
    (plain(&link) && link.ends_with(".m3u8")).then_some(link)
}

fn offer(choices: &mut Choices, link: &str, hint: &str) -> Result<bool> {
    if !plain(link) {
        return Ok(false);
    }
    if choices.registered(link, Some(hint)) {
        return Ok(true);
    }
    let mut key = DefaultHasher::new();
    key.write(link.as_bytes());
    if let Some(track) = media::video(
        link,
        None,
        Site::NAME,
        media::quality(hint),
        None,
        None,
        &format!("match-{:016x}", key.finish()),
    ) && matches!(track.format.as_deref(), Some("hls" | "mp4" | "webm"))
    {
        choices.direct.add(track)?;
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn selected(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
    if req.extraction()?.1.is_some() || edition.work_kind != Site::kind(target)? {
        return Err(Failure::Permission);
    }
    let page = format!("{}/{target}", Site::BASE);
    let html = web::fetch::<Site>(&page)?;
    let info = Site::details(target, &html)?;
    if !full(&info.title) {
        return Err(Failure::Unavailable);
    }
    let mut choices = Choices::default();
    let mut wrappers = BTreeSet::new();
    for selector in ["iframe[src]", "iframe[data-src]", "a.myButton[href]"] {
        let query = format!(
            ".entry-content {selector}:not([onclick]):not([hidden]):not([srcdoc]):not([data-drm]):not([data-key]):not([data-headers]):not([data-referer]):not([data-cookie]):not([data-encrypted]):not([data-license]):not([data-premium])"
        );
        for row in web::rows(
            &html,
            &query,
            &[
                ("", "src"),
                ("", "data-src"),
                ("", "href"),
                ("", "title"),
                ("", ""),
                ("", "class"),
            ],
            32,
        )? {
            let Some(raw) = (0..3).find_map(|i| web::field(&row, i)) else {
                continue;
            };
            let label = (3..6)
                .filter_map(|i| web::field(&row, i))
                .collect::<Vec<_>>()
                .join(" ");
            if !full(&label)
                || raw.contains(['?', '#', '@', '%', '\\'])
                || raw.split('/').any(|p| p == "." || p == "..")
            {
                continue;
            }
            let Some(link) = web::direct_url(&page, raw).filter(|s| plain(s)) else {
                continue;
            };
            if link == page || offer(&mut choices, &link, &label)? {
                continue;
            }
            if web::path::<Site>(&link).is_some_and(|path| {
                !path
                    .split('/')
                    .any(|p| matches!(p, "go" | "out" | "redirect" | "goto" | "ads" | "proxy"))
            }) {
                wrappers.insert(link);
            }
        }
    }
    // The ordinary selected-provider budget has room for a single explicit
    // local wrapper only. A different origin must have its own service.
    if wrappers.len() == 1
        && let Some(link) = wrappers.first()
    {
        let body = web::fetch::<Site>(link)?;
        let mut playlists = BTreeSet::new();
        for row in web::rows(
            &body,
            "script:not([src]):not([data-key]):not([data-drm])",
            &[("", "")],
            32,
        )? {
            if let Some(item) = web::field(&row, 0).and_then(playlist) {
                playlists.insert(item);
            }
        }
        if playlists.len() == 1
            && let Some(item) = playlists.first()
        {
            offer(&mut choices, item, "")?;
        }
    }
    choices.selected::<Site>(req, edition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_public_literal_init_call_and_full_replay() {
        assert_eq!(
            playlist("pl.init('//media.example.org/play.m3u8');").as_deref(),
            Some("https://media.example.org/play.m3u8")
        );
        for text in [
            "pl.init('https://media.example.org/play.m3u8?login=1')",
            "pl.init('https://media.example.org/' + key + '/v.m3u8')",
            "pl.init('https://media.example.org/a.m3u8');again()",
            "pl.init('http://media.example.org/play.m3u8')",
        ] {
            assert!(playlist(text).is_none());
        }
        assert!(!full("second half"));
        assert!(!full("Live preview"));
    }
}
