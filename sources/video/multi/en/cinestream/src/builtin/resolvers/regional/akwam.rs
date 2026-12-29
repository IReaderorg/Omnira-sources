// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream invokeAkwam and the public watch flow independently
//! described by cs-ar/Akwam. Requests belong to one selected stepped server.
use super::super::get;
use super::{
    AKWAM, Failure, ImdbTarget, Links, Row, Scope, coordinate, direct, emit, imdb, preview, rows,
    split_title, text, utilities,
};

// Match public paths, never transplant a path from another authority. Arabic
// slugs are accepted literally or as UTF-8 escapes, never as path controls.
fn slug(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let mut decoded = Vec::with_capacity(value.len());
    let mut bytes = value.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            decoded.push(b);
            continue;
        }
        let mut digit = || bytes.next().and_then(|v| char::from(v).to_digit(16));
        let (Some(a), Some(b)) = (digit(), digit()) else {
            return false;
        };
        let byte = (a * 16 + b) as u8;
        if byte.is_ascii() {
            return false;
        }
        decoded.push(byte);
    }
    std::str::from_utf8(&decoded).is_ok_and(|s| {
        s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            && !matches!(
                s.to_ascii_lowercase().as_str(),
                "login"
                    | "logout"
                    | "auth"
                    | "admin"
                    | "register"
                    | "account"
                    | "search"
                    | "oauth"
                    | "settings"
                    | "session"
                    | "redirect"
                    | "password"
                    | "api"
            )
    })
}

fn local(raw: &str, section: Option<&str>) -> Result<String, Failure> {
    let path = raw.strip_prefix(AKWAM.origin).unwrap_or(raw);
    let tail = path.strip_prefix('/').ok_or(Failure::Permission)?;
    let public = tail.strip_suffix('/').unwrap_or(tail);
    if path.len() > 768
        || !public.contains('/')
        || !public.split('/').all(slug)
        || direct::excluded(public)
        || preview(public)
    {
        return Err(Failure::Permission);
    }
    if section.is_some_and(|s| public.split('/').next() != Some(s)) {
        return Err(Failure::Stale);
    }
    Ok(format!("{}{path}", AKWAM.origin))
}

fn unique(selected: &mut Option<String>, url: String) -> Result<(), Failure> {
    if selected.as_ref().is_some_and(|other| other != &url) {
        return Err(Failure::Unavailable);
    }
    *selected = Some(url);
    Ok(())
}

fn next(body: &str, selector: &str, section: Option<&str>) -> Result<Option<String>, Failure> {
    let mut target = None;
    for row in rows(body, &format!("{selector}{CLEAR}"), &[("", "href")])? {
        if let [Some(href)] = row.as_slice() {
            unique(&mut target, local(href, section)?)?;
        }
    }
    Ok(target)
}

fn words(label: &str) -> Vec<String> {
    let clean: String = label
        .chars()
        .map(|v| match v {
            '٠'..='٩' => char::from(b'0' + (v as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (v as u32 - '۰' as u32) as u8),
            _ => v.to_ascii_lowercase(),
        })
        .collect();
    clean
        .split(|v: char| !v.is_alphanumeric())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect()
}

fn season_at(words: &[String]) -> Option<u32> {
    let first = words.first()?.as_str();
    if let Some(n) = coordinate(first) {
        return Some(n);
    }
    let unit = match first {
        "الأول" | "الاول" | "الحادي" => 1,
        "الثاني" => 2,
        "الثالث" => 3,
        "الرابع" => 4,
        "الخامس" => 5,
        "السادس" => 6,
        "السابع" => 7,
        "الثامن" => 8,
        "التاسع" => 9,
        "العاشر" => return Some(10),
        "العشرون" => return Some(20),
        "الثلاثون" => return Some(30),
        _ => return None,
    };
    match words.get(1).map(String::as_str) {
        Some("عشر") => Some(unit + 10),
        Some("والعشرون") => Some(unit + 20),
        _ if first == "الحادي" => None,
        _ => Some(unit),
    }
}

fn season(label: &str) -> Option<u32> {
    let words = words(label);
    let mut at = words
        .iter()
        .enumerate()
        .filter(|(_, v)| matches!(v.as_str(), "season" | "الموسم" | "موسم"));
    let (i, _) = at.next()?;
    if at.next().is_some() {
        return None;
    }
    let rest = &words[i + 1..];
    if rest.get(1).is_some_and(|next| {
        coordinate(next).is_some() || matches!(next.as_str(), "to" | "through" | "إلى")
    }) {
        return None;
    }
    season_at(rest)
}

fn select_episode(choices: &[Row], s: u32, e: u32) -> Result<String, Failure> {
    let mut target = None;
    for row in choices {
        let [Some(href), Some(label)] = row.as_slice() else {
            continue;
        };
        if label.len() > 512 || direct::excluded(label) || preview(label) {
            continue;
        }
        let parts = words(label);
        if parts
            .iter()
            .any(|w| matches!(w.as_str(), "season" | "الموسم" | "موسم"))
            && season(label) != Some(s)
        {
            continue;
        }
        let mut episodes = parts
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.as_str(), "episode" | "الحلقة" | "حلقة"));
        let Some((index, _)) = episodes.next() else {
            continue;
        };
        if episodes.next().is_some()
            || parts.get(index + 1).and_then(|n| coordinate(n)) != Some(e)
            || parts.get(index + 2).is_some_and(|v| {
                coordinate(v).is_some() || matches!(v.as_str(), "to" | "through" | "إلى" | "و")
            })
        {
            continue;
        }
        unique(&mut target, local(href, Some("episode"))?)?;
    }
    target.ok_or(Failure::Unavailable)
}

const CLEAR: &str = concat!(
    ":not([onclick]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-encrypted]):not([data-headers]):not([data-cookie]):not([data-referer])",
    ":not([data-trailer]):not([data-preview]):not([hidden]):not(.trailer):not(.ad)"
);

fn watch_rows(media: &[Row]) -> Vec<Row> {
    let mut tracks = vec![];
    for row in media {
        let [Some(src), size, name, mime, lang, kind] = row.as_slice() else {
            continue;
        };
        let file = src.to_ascii_lowercase();
        let subtitle = file.ends_with(".vtt") || file.ends_with(".srt");
        if subtitle != lang.is_some()
            || kind
                .as_deref()
                .is_some_and(|k| !subtitle || !matches!(k, "captions" | "subtitles"))
        {
            continue;
        }
        let label = if subtitle {
            name.clone().or_else(|| lang.clone())
        } else {
            let size = size.as_deref().and_then(coordinate).filter(|n| *n <= 9999);
            size.map(|value| format!("{value}p"))
                .or_else(|| name.clone())
                .or_else(|| Some(AKWAM.name.into()))
        };
        tracks.push(vec![Some(src.clone()), label, lang.clone(), mime.clone()]);
    }
    tracks
}

fn watch(html: &str, scope: Scope, links: &mut Links) -> Result<(), Failure> {
    let player = format!("video{CLEAR}");
    if rows(html, &player, &[("", "id")])?.len() != 1 {
        return Err(Failure::Unavailable);
    }
    let media = rows(
        html,
        &format!("{player} source[src]{CLEAR}, {player} track[src][srclang]{CLEAR}"),
        &[
            ("", "src"),
            ("", "size"),
            ("", "label"),
            ("", "type"),
            ("", "srclang"),
            ("", "kind"),
        ],
    )?;
    emit(AKWAM, scope, &watch_rows(&media), links)
}

// First choice is the site's own clear watch player. When the film page
// offers download links only, reuse the IMDb-checked HTML as step one of
// invokeAkwam.getLink. No retry after a denied or unsuccessful watch.
pub(super) fn resolve(
    target: &ImdbTarget<'_>,
    title: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    let (name, year) = split_title(title).ok_or(Failure::Permission)?;
    if name.len() > 256 || preview(name) || direct::excluded(name) {
        return Err(Failure::Unavailable);
    }
    let kind = if target.episode.is_some() {
        "series"
    } else {
        "movie"
    };
    let query = utilities::query(&format!("{}/search", AKWAM.origin), "q", name)
        .map_err(|_| Failure::InvalidResponse)?;
    let search = get(&format!(
        "{query}&section={kind}&year={year}&rating=0&formats=0&quality=0"
    ))?;
    let article = next(&search, "a.box[href]", Some(kind))?.ok_or(Failure::Unavailable)?;
    let body = get(&article)?;
    imdb(
        target.imdb,
        &rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    let headings = rows(&body, "h1.entry-title", &[("", "")])?;
    if headings
        .iter()
        .flatten()
        .flatten()
        .any(|v| direct::excluded(v) || preview(v))
    {
        return Err(Failure::Unavailable);
    }
    if let Some((s, e)) = target.episode {
        if season(text(&headings)?) != Some(s) {
            return Err(Failure::Stale);
        }
        let variants = rows(
            &body,
            &format!("h2 > a.text-white[href]{CLEAR}, #series-episodes a[href]{CLEAR}"),
            &[("", "href"), ("", "")],
        )?;
        let episode = select_episode(&variants, s, e)?;
        let page = get(&episode)?;
        let show = next(&page, "a.link-show[href]", None)?.ok_or(Failure::Unavailable)?;
        if show == episode || show == article {
            return Err(Failure::Stale);
        }
        return watch(&get(&show)?, Scope::Episode(s, e), links);
    }
    if let Some(show) = next(&body, "a.link-show[href]", None)? {
        if show == article {
            return Err(Failure::Stale);
        }
        return watch(&get(&show)?, Scope::Film, links);
    }
    let page = next(&body, "a.link-download[href]", None)?.ok_or(Failure::Unavailable)?;
    if page == article {
        return Err(Failure::Stale);
    }
    let file = next(&get(&page)?, "a.download-link[href]", None)?.ok_or(Failure::Unavailable)?;
    if file == page || file == article {
        return Err(Failure::Stale);
    }
    let media = rows(
        &get(&file)?,
        &format!("a.link[href]{CLEAR}"),
        &[("", "href"), ("", ""), ("", "hreflang"), ("", "type")],
    )?;
    emit(AKWAM, Scope::Film, &media, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn local_links_never_rewrite_an_external_authority() {
        for path in [
            "//outside.example/watch/1",
            "https://ak.sv.other.example/watch/1",
            "https://someone@ak.sv/movie/24",
            "/episode/%2e%2e/watch",
            "/watch/1?target=other",
            "/watch//1",
            "/logout/1",
            "/watch/1#next",
        ] {
            assert_eq!(local(path, None), Err(Failure::Permission));
        }
        assert_eq!(
            local("/movie/24", Some("movie")).as_deref(),
            Ok("https://ak.sv/movie/24")
        );
        assert_eq!(local("/episode/24", Some("series")), Err(Failure::Stale));
    }

    #[test]
    fn season_and_episode_are_separate_checked_coordinates() {
        assert_eq!(season("Quiet River الموسم الثاني"), Some(2));
        assert_eq!(season("Quiet River الموسم الثاني عشر"), Some(12));
        assert_eq!(season("Quiet River Season ٢"), Some(2));
        assert_eq!(season("Quiet River (2021)"), None);
        assert_eq!(season("Season 2 Season 3"), None);
        let candidates = [
            vec![Some("/episode/31".into()), Some("الحلقة ٣١".into())],
            vec![Some("/episode/3".into()), Some("الحلقة ٣".into())],
            vec![
                Some("/episode/23".into()),
                Some("Season 1 Episode 03".into()),
            ],
            vec![Some("/episode/35".into()), Some("Episode 03-05".into())],
        ];
        assert_eq!(
            select_episode(&candidates, 2, 3).as_deref(),
            Ok("https://ak.sv/episode/3")
        );
        assert_eq!(select_episode(&candidates, 2, 5), Err(Failure::Unavailable));
        let conflicting = [
            candidates[1].clone(),
            vec![Some("/episode/4".into()), Some("Episode 3".into())],
        ];
        assert_eq!(
            select_episode(&conflicting, 2, 3),
            Err(Failure::Unavailable)
        );
    }

    #[test]
    fn watch_keeps_labelled_mirrors_and_only_explicit_subtitle_tracks() {
        let src = |name: &str| {
            vec![
                Some(format!("https://{name}.example.org/q.mp4")),
                Some("720".into()),
                None,
                Some("video/mp4".into()),
                None,
                None,
            ]
        };
        let cc = |kind: &str| {
            vec![
                Some("/ar.vtt".to_owned()),
                None,
                Some("Arabic".into()),
                None,
                Some("ar".into()),
                Some(kind.into()),
            ]
        };
        let mut links = Links::default();
        let media = [
            src("first"),
            src("second"),
            src("first"),
            cc("chapters"),
            cc("captions"),
        ];
        let files = watch_rows(&media);
        assert_eq!(files.len(), 4);
        emit(AKWAM, Scope::Film, &files, &mut links).unwrap();
        let segment = links.segment(Edition::movie(), "selected").unwrap();
        assert_eq!(segment.tracks.len(), 3);
        assert_eq!(segment.tracks[0].label, "720p");
        assert_ne!(segment.tracks[0].key, segment.tracks[1].key);
        assert_eq!(segment.tracks[2].language.as_deref(), Some("ar"));
    }
}
