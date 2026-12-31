// SPDX-License-Identifier: GPL-3.0-or-later
//! Selected public branches of invokeBollyflix, invokeVegamovies (two
//! separately reviewed sites), and invokeMoviesdrive. Never visit an
//! extractor, token service or another origin under the article grant.
use super::super::get;
use super::{
    BOLLY, DRIVE, Failure, ImdbTarget, Links, MOD, ROG, Row, Scope, Site, TOP, VEGA, Value,
    coordinate, direct, imdb, lookup, mod_pages, rows,
};

pub(super) const CLEAR: &str = concat!(
    "[href]:not([onclick]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-encrypted]):not([data-headers]):not([data-cookie]):not([data-referer])",
    ":not([data-preview]):not([data-trailer]):not([hidden]):not(.trailer):not(.ad)",
    ":not(:is([data-locked],[data-premium],[data-token],[data-protected],[data-private]))"
);

pub(super) fn landing(site: Site, raw: &str) -> Result<String, Failure> {
    let path = raw.strip_prefix(site.base()).unwrap_or(raw);
    let tail = path.strip_prefix('/').ok_or(Failure::Permission)?;
    let segments = tail.strip_suffix('/').unwrap_or(tail);
    if segments.len() > 512
        || segments.split('/').count() > 4
        || direct::excluded(path)
        || !direct::public_control(path)
        || segments.split('/').any(|s| {
            s.is_empty()
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || matches!(
                    s.to_ascii_lowercase().as_str(),
                    "login"
                        | "logout"
                        | "admin"
                        | "auth"
                        | "oauth"
                        | "account"
                        | "wp-admin"
                        | "password"
                        | "redirect"
                        | "api"
                        | "register"
                        | "settings"
                        | "search"
                )
        })
    {
        return Err(Failure::Permission);
    }
    Ok(format!("{}{path}", site.base()))
}

fn matched(site: Site, json: &str, expected: &str) -> Result<String, Failure> {
    if json.len() > 512 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let response: Value = serde_json::from_str(json).map_err(|_| Failure::InvalidResponse)?;
    let hits = response["hits"]
        .as_array()
        .filter(|h| h.len() <= 64)
        .ok_or(Failure::InvalidResponse)?;
    // Vega and Rog sometimes return untagged suggestions alongside an exact
    // IMDb hit. Only fall back to one untagged article if there is no exact
    // hit at all. The article must still independently prove the IMDb ID.
    let require_id = site == DRIVE
        || hits
            .iter()
            .any(|hit| hit["document"]["imdb_id"] == expected);
    let mut selected = None;
    for hit in hits {
        let document = &hit["document"];
        if (require_id || !document["imdb_id"].is_null())
            && document["imdb_id"].as_str() != Some(expected)
        {
            continue;
        }
        let Some(href) = document["permalink"].as_str() else {
            continue;
        };
        let url = landing(site, href)?;
        if selected.as_ref().is_some_and(|other| other != &url) {
            return Err(Failure::Unavailable);
        }
        selected = Some(url);
    }
    selected.ok_or(Failure::Unavailable)
}

pub(super) fn matches_season(label: &str, season: u32) -> bool {
    // No episode or pack belongs in a whole-season heading.
    if label.len() > 512 || !Scope::Episode(season, u32::MAX).permits(label, "") {
        return false;
    }
    let lower = label.to_ascii_lowercase();
    let mut tokens = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|v| !v.is_empty());
    while let Some(word) = tokens.next() {
        if word == "season" {
            return tokens.next().and_then(coordinate) == Some(season);
        }
        if word
            .strip_prefix("season")
            .or_else(|| word.strip_prefix('s'))
            .and_then(coordinate)
            == Some(season)
        {
            return true;
        }
    }
    false
}

pub(super) fn quality(label: &str) -> Option<&str> {
    label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "480p" | "720p" | "1080p" | "2160p" | "4k"
            )
        })
}

pub(super) fn delivery(value: &str, resolution: &str) -> String {
    // Keep only the published quality and unambiguous audio metadata.
    let (lang, cut) = direct::audio(value);
    let mut hint = resolution.to_owned();
    if let Some(cut) = cut {
        hint.push(' ');
        hint.push_str(cut);
    }
    if let Some(lang) = lang {
        for word in value.split(|c: char| !c.is_ascii_alphabetic()) {
            if direct::language(&word.to_ascii_lowercase()) == Some(lang) {
                hint.push_str(&format!(" {word} audio"));
                break;
            }
        }
    }
    hint
}

pub(super) fn add_page(
    site: Site,
    href: &str,
    quality: &str,
    pages: &mut Vec<(String, String)>,
    foreign: &mut bool,
) {
    let Ok(url) = landing(site, href) else {
        *foreign = true;
        return;
    };
    pages.push((url, quality.into()));
}

// A directory can be linked repeatedly. A single address under conflicting
// audio or quality headings cannot identify either delivery reliably.
pub(super) fn finish_pages(
    pages: Vec<(String, String)>,
    foreign: bool,
) -> Result<Vec<(String, String)>, Failure> {
    if pages.is_empty() && foreign {
        return Err(Failure::Permission);
    }
    let mut seen = std::collections::BTreeMap::new();
    for (url, hint) in &pages {
        let first = seen.entry(url.as_str()).or_insert(Some(hint.as_str()));
        if first.is_some_and(|value| !value.eq_ignore_ascii_case(hint)) {
            *first = None;
        }
    }
    // Retain the publisher's first-seen order within the lookup budget.
    Ok(pages
        .iter()
        .filter(|(url, _)| seen.remove(url.as_str()).flatten().is_some())
        .cloned()
        .collect())
}

// A season directory may be called "Episodes", but an explicit episode
// or another season cannot inherit the selected season heading.
pub(super) fn index_control(site: Site, season: u32, label: &str, href: &str) -> bool {
    let lower = label.trim().to_ascii_lowercase();
    let title = match lower.as_str() {
        "episodes" | "single episodes" | "episode list" | "episode links" | "episode" => "",
        _ => label,
    };
    let path = href
        .strip_prefix(site.base())
        .unwrap_or(href)
        .trim_end_matches('/');
    let scope = Scope::Episode(season, u32::MAX);
    scope.permits(title, path.strip_suffix("/episodes").unwrap_or(path))
}

fn season_pages(site: Site, choices: &[Row], s: u32) -> Result<Vec<(String, String)>, Failure> {
    let mut pages = Vec::new();
    let mut active = None;
    let mut foreign = false;
    for row in choices {
        let [href, label, ..] = row.as_slice() else {
            continue;
        };
        let label = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            active = matches_season(label, s)
                .then(|| delivery(label, quality(label).unwrap_or_default()));
            if site == BOLLY
                && (quality(label).is_none() || label.to_ascii_lowercase().contains("download"))
            {
                active = None;
            }
            continue;
        };
        let Some(hint) = active.as_deref() else {
            continue;
        };
        if !index_control(site, s, label, href) {
            continue;
        }
        if matches!(site, VEGA | ROG) {
            let text = label.to_ascii_lowercase();
            if !["v-cloud", "vcloud", "single", "episode", "g-direct"]
                .iter()
                .any(|tag| text.contains(tag))
            {
                continue;
            }
        }
        let hint = delivery_hint(label, hint);
        add_page(site, href, &hint, &mut pages, &mut foreign);
    }
    finish_pages(pages, foreign)
}

fn episode_files(site: Site, media: &[Row], s: u32, e: u32, hint: &str) -> Vec<Row> {
    let mut selected = false;
    let mut group = String::new();
    let mut files = Vec::new();
    for row in media {
        let [href, title, lang, mime] = row.as_slice() else {
            continue;
        };
        let title = title.as_deref().unwrap_or_default();
        let Some(href) = href else {
            selected = Scope::Season(s, e).permits(title, "");
            group.clear();
            if selected {
                group = delivery_hint(title, hint);
            }
            continue;
        };
        if site == BOLLY {
            selected = Scope::Season(s, e).permits(title, "");
        }
        if !selected {
            continue;
        }
        let group = if site == BOLLY { hint } else { group.as_str() };
        let title = if lang.is_some() || href.ends_with(".vtt") || href.ends_with(".srt") {
            title.to_owned()
        } else {
            with_delivery(title, group)
        };
        files.push(vec![
            Some(href.clone()),
            Some(title),
            lang.clone(),
            mime.clone(),
        ]);
    }
    files
}

pub(super) fn delivery_hint(title: &str, hint: &str) -> String {
    let source = if direct::audio(title) == (None, None) {
        hint
    } else {
        title
    };
    let resolution = quality(title).or_else(|| quality(hint)).unwrap_or_default();
    delivery(source, resolution)
}

pub(super) fn with_delivery(title: &str, hint: &str) -> String {
    let source = if direct::audio(title) == (None, None) {
        hint
    } else {
        ""
    };
    let resolution = if quality(title).is_none() {
        quality(hint).unwrap_or_default()
    } else {
        ""
    };
    let suffix = delivery(source, resolution);
    format!("{title} {}", suffix.trim()).trim().to_owned()
}

pub(super) fn links_from(body: &str, selector: &str) -> Result<Vec<Row>, Failure> {
    rows(
        body,
        selector,
        &[("", "href"), ("", ""), ("", "hreflang"), ("", "type")],
    )
}

fn episode_index(site: Site, body: &str, season: u32) -> Result<Vec<(String, String)>, Failure> {
    let selector = match site {
        BOLLY => format!(
            "div.thecontent.clearfix > h4:not([href]), div.thecontent.clearfix > h4 + * a{CLEAR}"
        ),
        DRIVE => format!("h5:not([href]), h5 + * a{CLEAR}"),
        _ => format!(":is(h3,h4):not([href]), :is(h3,h4) + * a{CLEAR}"),
    };
    season_pages(site, &links_from(body, &selector)?, season)
}

fn film_index(site: Site, body: &str) -> Result<Vec<(String, String)>, Failure> {
    let mut pages = vec![];
    let mut foreign = false;
    if site == DRIVE {
        let selector = format!("h5:not([href]), h5 > a{CLEAR}");
        return film_pages(&links_from(body, &selector)?);
    }
    for row in rows(
        body,
        &format!("a{CLEAR}"),
        &[("", "href"), ("button.dwd-button", "")],
    )? {
        if let [Some(href), Some(button)] = row.as_slice()
            && Scope::Film.permits(button, href)
            && direct::public_control(button)
        {
            let hint = delivery(button, quality(button).unwrap_or_default());
            add_page(site, href, &hint, &mut pages, &mut foreign);
        }
    }
    finish_pages(pages, foreign)
}

fn film_pages(links: &[Row]) -> Result<Vec<(String, String)>, Failure> {
    let mut pages = Vec::new();
    let mut foreign = false;
    let mut current = None;
    for row in links {
        let [href, label, ..] = row.as_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            current = (text.len() <= 512 && Scope::Film.permits(text, ""))
                .then(|| delivery_hint(text, ""));
            continue;
        };
        if let Some(hint) = current.as_deref()
            && Scope::Film.permits(text, href)
        {
            add_page(
                DRIVE,
                href,
                &delivery_hint(text, hint),
                &mut pages,
                &mut foreign,
            );
        }
    }
    finish_pages(pages, foreign)
}

pub(super) fn resolve(
    site: Site,
    kind: &str,
    target: &ImdbTarget<'_>,
    links: &mut Links,
) -> Result<super::super::film::Choices, Failure> {
    if site == DRIVE
        && target.episode.is_none()
        && !omnira_regional_video::routing::ROUTING.supported()
    {
        return Err(Failure::Unsupported);
    }
    let article = if matches!(site, BOLLY | TOP | MOD) {
        lookup(site, target, None)?
    } else {
        let page = if site == DRIVE { "" } else { "&page=1" };
        let search = format!("{}/search.php?q={}{page}", site.base(), target.imdb);
        matched(site, &get(&search)?, target.imdb)?
    };
    let body = get(&article)?;
    let ids = rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?;
    if site != DRIVE || !ids.is_empty() {
        imdb(target.imdb, &ids)?;
    }
    let (pages, scope) = if matches!(site, TOP | MOD) {
        let scope = target
            .episode
            .map_or(Scope::Film, |(s, e)| Scope::Episode(s, e));
        (mod_pages::index(site, &body, target.episode)?, scope)
    } else if let Some((s, e)) = target.episode {
        (episode_index(site, &body, s)?, Scope::Episode(s, e))
    } else {
        (film_index(site, &body)?, Scope::Film)
    };
    let mut files = Vec::new();
    let mut failure = Failure::Unavailable;
    let read = |page: &str, quality: &str| -> Result<Vec<Row>, Failure> {
        if matches!(site, MOD | TOP) {
            mod_pages::files(site, page, target.episode, quality)
        } else if let Some((s, e)) = target.episode {
            let selector = match site {
                BOLLY => format!("article h3 a{CLEAR}"),
                DRIVE => format!("h5:not([href]), :is(h5 + * a,h5 + * + * a){CLEAR}"),
                _ => format!("h4:not([href]), h4 + * a{CLEAR}"),
            };
            Ok(episode_files(
                site,
                &links_from(page, &selector)?,
                s,
                e,
                quality,
            ))
        } else {
            let selector = if site == DRIVE {
                format!("a{CLEAR}")
            } else {
                format!("p > a{CLEAR}")
            };
            let mut files = links_from(page, &selector)?;
            for row in &mut files {
                if let [Some(href), label, None, _] = row.as_mut_slice()
                    && !href.ends_with(".vtt")
                    && !href.ends_with(".srt")
                {
                    *label = Some(with_delivery(label.as_deref().unwrap_or_default(), quality));
                }
            }
            Ok(files)
        }
    };
    // The article and search have consumed two of four distinct GETs.
    for (url, quality) in pages.into_iter().filter(|(url, _)| *url != article).take(2) {
        let rows = get(&url).and_then(|page| read(&page, &quality));
        match rows {
            Ok(rows) => files.extend(rows),
            Err(err @ (Failure::Removed | Failure::Unavailable | Failure::InvalidResponse)) => {
                failure = err;
            }
            // An access failure ends further lookups. Independent public
            // rows already read can still be filtered and returned.
            Err(err) if files.is_empty() => return Err(err),
            Err(err) => {
                failure = err;
                break;
            }
        }
    }
    if files.is_empty() {
        return Err(failure);
    }
    direct::routed(site, kind, scope, &files, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn anchor(url: &str, label: &str) -> Row {
        vec![Some(url.into()), Some(label.into()), None, None]
    }

    fn header(label: &str) -> Row {
        vec![None, Some(label.into()), None, None]
    }

    #[test]
    fn mdrive_does_not_fetch_foreign_or_serial_landings_for_a_film() {
        let choices = [
            header("Season 2"),
            anchor("/season-two/", "1080p"),
            header("Movie 720p"),
            anchor("/file-index/", "Watch"),
            anchor("https://foreign.example.org/file/", "Watch"),
            anchor("/file-index/", "Watch"),
            header("Trailer"),
            anchor("/clip/", "Watch"),
        ];
        assert_eq!(
            film_pages(&choices).unwrap(),
            [(
                "https://new8.moviesdrive.cyou/file-index/".into(),
                "720p".into()
            ),]
        );
        assert_eq!(
            film_pages(&[
                header("Film"),
                anchor("https://foreign.example.org/a", "Watch")
            ]),
            Err(Failure::Permission)
        );
    }

    #[test]
    fn duplicate_directories_cannot_claim_incompatible_editions() {
        let pages = season_pages(
            ROG,
            &[
                header("Season 2 Hindi Dubbed 720p"),
                anchor("/both/", "Single Episodes"),
                anchor("/only/", "Single Episodes"),
                header("Season 2 Tamil Dubbed 720p"),
                anchor("/both/", "Single Episodes"),
                header("Season 2 Hindi Dubbed 720p"),
                anchor("/both/", "Single Episodes"),
            ],
            2,
        )
        .unwrap();
        assert_eq!(pages.len(), 1);
        assert!(pages[0].0.ends_with("/only/"));
        assert_eq!(direct::audio(&pages[0].1), (Some("hi"), Some("Dubbed")));
    }

    #[test]
    fn sister_sites_require_the_production_country_not_the_audio_label() {
        let local = super::super::indian_production(&json!({"country":"Canada, India"}));
        assert!(ROG.eligible("movie", local));
        assert!(!VEGA.eligible("movie", local));
        let other =
            super::super::indian_production(&json!({"country":"Indonesia","language":"Hindi"}));
        assert!(VEGA.eligible("series", other));
        assert!(!ROG.eligible("series", other));
        assert!(!VEGA.eligible("movie", None));
        assert!(!ROG.eligible("movie", None));
        assert!(!ROG.eligible("anime", local));
        assert!(VEGA.eligible("anime", local));
        assert!(!BOLLY.stepped("movie"));
        assert!(BOLLY.stepped("series"));
    }

    #[test]
    fn hit_must_be_unique_and_local_and_drive_requires_the_identifier_in_search() {
        let result = r#"{"hits":[{"document":{"imdb_id":"tt9100101","permalink":"/one/"}},{"document":{"imdb_id":"tt9100102","permalink":"/two/"}}]}"#;
        assert_eq!(
            matched(DRIVE, result, "tt9100101").as_deref(),
            Ok("https://new8.moviesdrive.cyou/one/")
        );
        let anonymous = r#"{"hits":[{"document":{"permalink":"/one/"}}]}"#;
        assert_eq!(
            matched(DRIVE, anonymous, "tt9100101"),
            Err(Failure::Unavailable)
        );
        assert_eq!(
            matched(VEGA, anonymous, "tt9100101").as_deref(),
            Ok("https://1vegamovies.shop/one/")
        );
        assert_eq!(
            matched(VEGA, &result.replace("tt9100102", "tt9100101"), "tt9100101"),
            Err(Failure::Unavailable)
        );
        assert_eq!(
            landing(ROG, "https://1vegamovies.shop/one/"),
            Err(Failure::Permission)
        );
        assert_eq!(landing(BOLLY, "/page/?id=123"), Err(Failure::Permission));
    }

    #[test]
    fn scoped_episode_delivery_metadata_stops_at_the_next_heading() {
        let rows = [
            header("Episode 03 Hindi Dubbed 1080p"),
            anchor("https://vcloud.fit/file/Unit03", "V-Cloud"),
            header("Episode 30"),
            anchor("https://vcloud.fit/file/Unit30", "Wrong"),
        ];
        for site in [VEGA, ROG, DRIVE] {
            let selected = episode_files(site, &rows, 2, 3, "720p");
            assert_eq!(selected.len(), 1);
            let label = selected[0][1].as_deref().unwrap();
            assert_eq!(quality(label), Some("1080p"));
            assert_eq!(direct::audio(label), (Some("hi"), Some("Dubbed")));
        }
        assert_eq!(
            with_delivery("English audio 480p", "Hindi audio 720p"),
            "English audio 480p"
        );
    }

    #[test]
    fn a_wrong_season_or_episode_index_never_spends_a_lookup() {
        for site in [BOLLY, VEGA, ROG, DRIVE] {
            let pages = season_pages(
                site,
                &[
                    header("Season02 720p"),
                    anchor("/s20/", "Single Episodes"),
                    anchor("/other/", "V-Cloud Season 20"),
                    anchor("/s2/episode3/", "Episodes"),
                    anchor("/season2/episodes/", "Single Episodes"),
                ],
                2,
            )
            .unwrap();
            assert_eq!(
                pages,
                [(format!("{}/season2/episodes/", site.base()), "720p".into())]
            );
        }
    }

    #[test]
    fn headings_bound_each_season_and_distinct_episode_mirrors() {
        let groups = [
            header("Season 02 720p"),
            anchor("/selected/", "Episodes"),
            header("Season 20 1080p"),
            anchor("/wrong/", "Episodes"),
            header("Season 02 480p"),
            anchor("https://foreign.example/other", "Episodes"),
        ];
        let pages = season_pages(BOLLY, &groups, 2).unwrap();
        assert_eq!(
            pages,
            [(
                "https://new.bollyflix.ng/selected/".to_owned(),
                "720p".into()
            )]
        );
        assert!(!matches_season("Season 02-03 1080p", 2));
        assert!(!matches_season("Season 02 Episodes 1 to 8", 2));
        let options = [
            header("Ep3"),
            anchor("/movie-a.mp4", "First"),
            anchor("/movie-b.mp4", "Second"),
            header("Ep30"),
            anchor("/wrong.mp4", "Third"),
        ];
        let files = episode_files(DRIVE, &options, 2, 3, "720p");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0][1].as_deref(), Some("First 720p"));
        assert_eq!(files[1][0].as_deref(), Some("/movie-b.mp4"));
        let options = [
            anchor("/one.mp4", "Episode 03"),
            anchor("/many.mp4", "Episode 03-07"),
        ];
        assert_eq!(episode_files(BOLLY, &options, 2, 3, "").len(), 1);
    }
}
