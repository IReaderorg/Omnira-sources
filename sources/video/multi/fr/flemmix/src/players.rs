// SPDX-License-Identifier: Apache-2.0
use super::{Episode, Failure, Flemmix, Links, Result, Web, media, web};
use omnira_source_sdk::content::Track;
use std::collections::BTreeSet;

fn marker(s: &str) -> Option<(u32, &'static str)> {
    let value = s.trim_start_matches(['#', '.']).to_ascii_lowercase();
    let code = value
        .strip_prefix("episode")
        .or_else(|| value.strip_prefix("ep"))?
        .trim_start_matches(['-', '_']);
    let digits = code.bytes().take_while(u8::is_ascii_digit).count();
    let n = code[..digits]
        .parse()
        .ok()
        .filter(|n| (1..=999_999).contains(n))?;
    let lang = match code[digits..].trim_start_matches(['-', '_']) {
        "vf" | "" => "vf",
        "vs" | "vostfr" => "vostfr",
        _ => return None,
    };
    Some((n, lang))
}

// Interactive fiches need a provider-confirmed tap. A static HTTP
// response cannot supply that confirmation, so never inspect such controls.
fn passive(body: &str) -> Result<()> {
    let gated = "script:not([type='application/ld+json']):not([type='application/json']), \
        [onload], [onclick], [data-unlock], [data-consent], [data-ad-tag], [data-age-gate], \
        [data-premium], [data-private], input[type=password]";
    if !web::rows(body, gated, &[("", "id")], 1)?.is_empty() {
        return Err(Failure::Permission);
    }
    Ok(())
}

fn media_url(value: &str) -> Option<String> {
    if value.contains(['?', '#', '@', '\\', '|', '%'])
        || !(value.starts_with("https://") || value.starts_with('/') && !value.starts_with("//"))
        || value.split('/').any(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "." | ".." | "proxy" | "embed" | "trailer" | "preview" | "ads"
            )
        })
    {
        return None;
    }
    web::direct_url(&format!("{}/", Flemmix::BASE), value)
}

fn marker_rows(body: &str) -> Result<Vec<(u32, &'static str, String, bool)>> {
    passive(body)?;
    let mut result = vec![];
    let mut seen = BTreeSet::new();
    for row in web::rows(
        body,
        "[id^=ep], [class*=ep], [rel*=ep], [id^=EP], [class*=EP], [rel*=EP], [id^=Ep], [class*=Ep], [rel*=Ep]",
        &[
            ("", "id"),
            ("", "class"),
            ("", "rel"),
            ("", "data-v"),
            ("", "href"),
            ("", "onclick"),
            ("", "src"),
            ("[data-v]:not([data-v^='fx1_'])", "data-v"),
            ("[onclick*=loadVideo]", "onclick"),
            ("video[src],source[src],iframe[data-player]", "src"),
            ("a[href]", "href"),
            ("[data-src]", "data-src"),
        ],
        1024,
    )? {
        let mut labels = BTreeSet::new();
        for (i, attr) in ["id", "class", "rel"].into_iter().enumerate() {
            let Some(value) = web::field(&row, i) else {
                continue;
            };
            for word in value.split_whitespace() {
                let Some((n, lang)) = marker(word) else {
                    continue;
                };
                if !labels.insert((n, lang)) {
                    continue;
                }
                if labels.len() > 1 || word.len() > 32 {
                    return Err(Failure::InvalidResponse);
                }
                let selector = format!("[{attr}~='{word}']");
                {
                    let visible = row.iter().skip(3).flatten().any(|val| {
                        let v = onclick(val).unwrap_or(val);
                        (v.starts_with("https://") || v.starts_with('/'))
                            && [".mp4", ".m3u8", ".webm", ".mpd"]
                                .iter()
                                .any(|ext| v.ends_with(ext))
                            && !v.contains(['?', '#', '@', '%', '|', '\\'])
                    });
                    if seen.insert((selector.clone(), visible)) {
                        result.push((n, lang, selector, visible));
                    }
                }
            }
        }
    }
    Ok(result)
}

fn onclick(raw: &str) -> Option<&str> {
    let value = raw
        .trim()
        .trim_end_matches(';')
        .strip_prefix("loadVideo")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?
        .trim();
    let quote = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (url, tail) = value[1..].split_once(quote)?;
    (tail.trim().is_empty() || tail.trim() == ",this" || tail.trim() == ", this").then_some(url)
}

fn choices(html: &str, selected: Option<(u32, &str)>, language: &str) -> Result<Vec<Track>> {
    let markers = marker_rows(html)?;
    let mut selectors = if let Some((episode, lang)) = selected {
        markers
            .into_iter()
            .filter_map(|(n, l, q, _)| (n == episode && l == lang).then_some(q))
            .collect::<Vec<_>>()
    } else {
        if !markers.is_empty() {
            return Err(Failure::Stale);
        }
        vec![
            ".video-box".into(),
            ".linkstab".into(),
            ".hostsblock".into(),
            "iframe#x_player".into(),
            "iframe#x_player_wfx".into(),
        ]
    };
    selectors.sort();
    selectors.dedup();
    if selectors.is_empty() {
        return Err(Failure::Stale);
    }
    if selectors.len() > 12 {
        return Err(Failure::InvalidResponse);
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for selector in selectors {
        if selected.is_some() {
            // Overlapping episode containers make the nearest parent
            // ambiguous. Do not collect another episode's descendants.
            let nested = format!(
                "{selector} [id^=ep], {selector} [rel*=ep], {selector} [class*=ep], {selector} [id^=EP], {selector} [rel*=EP], {selector} [class*=EP], {selector} [id^=Ep], {selector} [rel*=Ep], {selector} [class*=Ep]"
            );
            if web::rows(html, &nested, &[("", "id"), ("", "class"), ("", "rel")], 64)?
                .iter()
                .flatten()
                .flatten()
                .flat_map(|s| s.split_whitespace())
                .filter_map(marker)
                .any(|(n, l)| Some((n, l)) != selected)
            {
                return Err(Failure::Stale);
            }
        }
        let gated = [
            "hidden",
            "data-drm",
            "data-license",
            "data-locked",
            "data-headers",
            "data-encrypted",
            "data-preview",
        ];
        if web::rows(html, &selector, &gated.map(|key| ("", key)), 16)?
            .iter()
            .flatten()
            .any(Option::is_some)
        {
            continue;
        }
        let videos = web::rows(
            html,
            &format!("{selector} video"),
            &[
                ("", "data-drm"),
                ("", "data-license"),
                ("", "data-headers"),
                ("", "data-encrypted"),
                ("", "data-preview"),
                ("", "hidden"),
            ],
            2,
        )?;
        if videos.len() > 1 || videos.iter().flatten().any(Option::is_some) {
            continue;
        }
        let before = out.len();
        let pattern = format!(
            "{selector}, {selector} [data-v], {selector} [onclick*=loadVideo], {selector} video, {selector} video source, {selector} a, {selector} iframe[data-player]"
        );
        // Host projections allow twelve fields. Use the identical DOM order for access flags.
        let flags = web::rows(html, &pattern, &gated.map(|key| ("", key)), 128)?;
        for row in web::rows(
            html,
            &pattern,
            &[
                ("", "data-v"),
                ("", "onclick"),
                ("", "src"),
                ("", "data-src"),
                ("", "data-embed"),
                ("", "href"),
                ("", "title"),
                ("", "data-quality"),
                ("", "label"),
                ("", "type"),
            ],
            128,
        )?
        .into_iter()
        .zip(flags)
        {
            let (row, restrictions) = row;
            if restrictions.iter().any(Option::is_some)
                || web::field(&row, 0).is_some_and(|v| v.starts_with("fx1_"))
            {
                continue;
            }
            let name = web::field(&row, 6)
                .and_then(media::label)
                .unwrap_or(Flemmix::NAME);
            let quality = web::field(&row, 7)
                .or_else(|| web::field(&row, 8))
                .or_else(|| web::field(&row, 6))
                .and_then(media::quality);
            for value in [
                web::field(&row, 0),
                web::field(&row, 1).and_then(onclick),
                web::field(&row, 2),
                web::field(&row, 3),
                web::field(&row, 4),
                web::field(&row, 5),
            ]
            .into_iter()
            .flatten()
            {
                let Some(url) = media_url(value) else {
                    continue;
                };
                if !seen.insert(url.clone()) {
                    continue;
                }
                let audio = (language == "vf").then_some("fr");
                let host = url
                    .trim_start_matches("https://")
                    .split('/')
                    .next()
                    .unwrap_or("");
                let mirror = host.replace('.', "-");
                if let Some(mut track) = media::video(
                    &url,
                    web::field(&row, 9),
                    name,
                    quality,
                    None,
                    audio,
                    &mirror,
                ) {
                    if !language.is_empty() {
                        track
                            .label
                            .push_str(&format!(" · {}", language.to_ascii_uppercase()));
                    }
                    out.push(track);
                }
            }
        }
        if videos.len() == 1 && out.len() > before {
            let fields = &[
                ("", "src"),
                ("", "srclang"),
                ("", "type"),
                ("", "label"),
                ("", "data-headers"),
                ("", "data-license"),
                ("", "data-drm"),
            ];
            let captions = format!(
                "{selector} video track[kind=captions], {selector} video track[kind=subtitles]"
            );
            for row in web::rows(html, &captions, fields, 16)? {
                if row[4..].iter().any(Option::is_some) {
                    continue;
                }
                if let Some(url) = web::field(&row, 0).and_then(media_url)
                    && let Some(code) = web::field(&row, 1)
                    && let Some(mut caption) = media::caption(&url, code, web::field(&row, 2))
                    && seen.insert(url)
                {
                    if let Some(label) = web::field(&row, 3).and_then(media::label) {
                        caption.label = label.into();
                    }
                    out.push(caption);
                }
            }
        }
    }
    if out.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(out)
}

fn voice(path: &str) -> &'static str {
    match path.split('/').next() {
        Some("vf") => "vf",
        Some("vostfr") => "vostfr",
        _ => "",
    }
}

fn episode_path(path: &str, n: u32, lang: &str) -> Option<String> {
    let base = path.strip_suffix(".html")?;
    let target = format!("{base}/ep/{n}/{lang}");
    web::route(&target).ok()?;
    Some(target)
}

pub(super) fn selection(target: &str) -> Option<(String, Option<u32>, String)> {
    if Flemmix::kind(target) == Ok("movie") {
        return Some((target.into(), None, voice(target).into()));
    }
    let (path, suffix) = target.rsplit_once("/ep/")?;
    let (n, lang) = suffix.split_once('/')?;
    let n = n
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=999_999).contains(n))?;
    if !matches!(lang, "vf" | "vostfr") {
        return None;
    }
    let path = format!("{path}.html");
    if Flemmix::kind(&path) != Ok("series") || episode_path(&path, n, lang)? != target {
        return None;
    }
    Some((path, Some(n), lang.to_string()))
}

pub(super) fn index(path: &str, body: &str) -> Result<Vec<Episode>> {
    if Flemmix::kind(path)? == "movie" {
        choices(body, None, voice(path))?;
        return web::film::<Flemmix>(path, &Flemmix::details(path, body)?.title);
    }
    let season = web::ordinal(path, &["saison", "season"]);
    let mut rows = vec![];
    let mut pairs = BTreeSet::new();
    for (n, lang, _, visible) in marker_rows(body)? {
        if !visible {
            continue;
        }
        if !pairs.insert((n, lang)) {
            continue;
        }
        let target = episode_path(path, n, lang).ok_or(Failure::InvalidResponse)?;
        rows.push(Episode {
            target,
            number: Some(n),
            title: format!("Épisode {n} · {}", lang.to_ascii_uppercase()),
            season: season
                .filter(|n| *n > 0)
                .map(|s| (s, format!("Saison {s}"))),
        });
    }
    rows.sort_by(|a, b| a.number.cmp(&b.number).then(a.title.cmp(&b.title)));
    Ok(rows)
}

pub(super) fn deliver(target: &str, links: &mut Links) -> Result<()> {
    let (path, episode, language) = selection(target).ok_or(Failure::Permission)?;
    let html = super::transport::get(&path)?;
    super::verify(&path, &html)?;
    for track in choices(&html, episode.map(|n| (n, language.as_str())), &language)? {
        links.add(track)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_selects_one_language_without_global_fallback() {
        assert_eq!(marker("#episode_002-vs"), Some((2, "vostfr")));
        assert_eq!(marker(".ep7"), Some((7, "vf")));
        assert_eq!(marker("episode-0-vf"), None);
        assert_eq!(marker("ep2-other"), None);
        assert_eq!(onclick("loadVideo('a', this);"), Some("a"));
        assert_eq!(onclick("loadVideo(untrusted())"), None);
        assert!(selection("serie-en-streaming/80-river/ep/01/vf").is_none());
    }
}
