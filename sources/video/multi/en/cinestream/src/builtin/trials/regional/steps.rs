// SPDX-License-Identifier: GPL-3.0-or-later
//! Selected public branches of invokeBollyflix, invokeVegamovies (two
//! separately reviewed sites), and invokeMoviesdrive. Never visit an
//! extractor, token service or another origin under the article grant.
use super::super::get;
use super::{
    BOLLY, DRIVE, Failure, ImdbTarget, Links, ROG, Row, Scope, Site, VEGA, Value, coordinate, direct,
    imdb, lookup, rows,
};

pub(super) const CLEAR: &str = concat!(
    "[href]:not([onclick]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-encrypted]):not([data-headers]):not([data-cookie]):not([data-referer])",
    ":not([data-preview]):not([data-trailer]):not([hidden]):not(.trailer):not(.ad)"
);

pub(super) fn landing(site: Site, raw: &str) -> Result<String, Failure> {
    let path = raw.strip_prefix(site.origin).unwrap_or(raw);
    let tail = path.strip_prefix('/').ok_or(Failure::Permission)?;
    let segments = tail.strip_suffix('/').unwrap_or(tail);
    if segments.len() > 512
        || segments.split('/').count() > 4
        || direct::excluded(path)
        || segments.split('/').any(|s| {
            s.is_empty()
                || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || matches!(
                    s.to_ascii_lowercase().as_str(),
                    "login" | "logout" | "admin" | "auth" | "oauth" | "account" | "wp-admin"
                        | "password" | "redirect" | "api" | "register" | "settings" | "search"
                )
        })
    {
        return Err(Failure::Permission);
    }
    Ok(format!("{}{path}", site.origin))
}

fn matched(site: Site, json: &str, expected: &str) -> Result<String, Failure> {
    if json.len() > 512 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let response: Value = serde_json::from_str(json).map_err(|_| Failure::InvalidResponse)?;
    let hits = response["hits"].as_array().filter(|h| h.len() <= 64)
        .ok_or(Failure::InvalidResponse)?;
    let mut selected = None;
    for hit in hits {
        let document = &hit["document"];
        if document["imdb_id"].is_null() {
            if site == DRIVE {
                continue;
            }
        } else if document["imdb_id"].as_str() != Some(expected) {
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
    let mut tokens = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|v| !v.is_empty());
    while let Some(word) = tokens.next() {
        if word == "season" {
            return tokens.next().and_then(coordinate) == Some(season);
        }
        if word.strip_prefix('s').and_then(coordinate) == Some(season) {
            return true;
        }
    }
    false
}

pub(super) fn quality(label: &str) -> Option<&str> {
    label.split(|c: char| !c.is_ascii_alphanumeric()).find(|word| {
        matches!(word.to_ascii_lowercase().as_str(), "480p" | "720p" | "1080p" | "2160p" | "4k")
    })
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
    if !pages.iter().any(|(other, _)| *other == url) {
        pages.push((url, quality.into()));
    }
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
            active = matches_season(label, s).then(|| quality(label).unwrap_or_default());
            if site == BOLLY && (active == Some("") || label.to_ascii_lowercase().contains("download")) {
                active = None;
            }
            continue;
        };
        let Some(hint) = active else { continue };
        if direct::excluded(label) || super::preview(label) {
            continue;
        }
        if matches!(site, VEGA | ROG) {
            let text = label.to_ascii_lowercase();
            if !["v-cloud", "single", "episode", "g-direct"].iter().any(|tag| text.contains(tag)) {
                continue;
            }
        }
        add_page(site, href, hint, &mut pages, &mut foreign);
    }
    if pages.is_empty() && foreign {
        return Err(Failure::Permission);
    }
    Ok(pages)
}

fn episode_files(site: Site, media: &[Row], s: u32, e: u32, hint: &str) -> Vec<Row> {
    let mut selected = false;
    let mut files = Vec::new();
    for row in media {
        let [href, title, lang, mime] = row.as_slice() else { continue };
        let title = title.as_deref().unwrap_or_default();
        let Some(href) = href else {
            selected = Scope::Season(s, e).permits(title, "");
            continue;
        };
        if site == BOLLY {
            selected = Scope::Season(s, e).permits(title, "");
        }
        if !selected {
            continue;
        }
        let title = if hint.is_empty() || quality(title).is_some() || lang.is_some() {
            title.to_owned()
        } else {
            format!("{title} {hint}")
        };
        files.push(vec![Some(href.clone()), Some(title), lang.clone(), mime.clone()]);
    }
    files
}

pub(super) fn links_from(body: &str, selector: &str) -> Result<Vec<Row>, Failure> {
    rows(body, selector, &[("", "href"), ("", ""), ("", "hreflang"), ("", "type")])
}

fn episode_index(site: Site, body: &str, season: u32) -> Result<Vec<(String, String)>, Failure> {
    let selector = match site {
        BOLLY => format!("div.thecontent.clearfix > h4:not([href]), div.thecontent.clearfix > h4 + * a{CLEAR}"),
        DRIVE => format!("h5:not([href]), h5 + * a{CLEAR}"),
        _ => format!("h3:not([href]), h4:not([href]), h3 + * a{CLEAR}, h4 + * a{CLEAR}"),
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
    for row in rows(body, &format!("a{CLEAR}"), &[("", "href"), ("button.dwd-button", "")])? {
        if let [Some(href), Some(button)] = row.as_slice()
            && Scope::Film.permits(button, "")
        {
            add_page(site, href, "", &mut pages, &mut foreign);
        }
    }
    if pages.is_empty() && foreign {
        return Err(Failure::Permission);
    }
    Ok(pages)
}

fn film_pages(links: &[Row]) -> Result<Vec<(String, String)>, Failure> {
    let mut pages = Vec::new();
    let mut foreign = false;
    let mut current = None;
    for row in links {
        let [href, label, ..] = row.as_slice() else { continue };
        let text = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            current = (text.len() <= 512 && Scope::Film.permits(text, ""))
                .then(|| quality(text).unwrap_or_default());
            continue;
        };
        if let Some(hint) = current
            && Scope::Film.permits(text, href)
        {
            add_page(DRIVE, href, quality(text).unwrap_or(hint), &mut pages, &mut foreign);
        }
    }
    if pages.is_empty() && foreign {
        return Err(Failure::Permission);
    }
    Ok(pages)
}

pub(super) fn resolve(
    site: Site,
    target: &ImdbTarget<'_>,
    links: &mut Links,
) -> Result<super::super::film::Choices, Failure> {
    if site == DRIVE && target.episode.is_none() && !omnira_regional_video::routing::ROUTING.supported() {
        return Err(Failure::Unsupported);
    }
    let article = if site == BOLLY {
        lookup(site, target, None)?
    } else {
        let page = if site == DRIVE { "" } else { "&page=1" };
        let search = format!("{}/search.php?q={}{page}", site.origin, target.imdb);
        matched(site, &get(&search)?, target.imdb)?
    };
    let body = get(&article)?;
    let ids = rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?;
    if site != DRIVE || !ids.is_empty() {
        imdb(target.imdb, &ids)?;
    }
    let (pages, scope) = if let Some((s, e)) = target.episode {
        (episode_index(site, &body, s)?, Scope::Episode(s, e))
    } else {
        (film_index(site, &body)?, Scope::Film)
    };
    let mut files = Vec::new();
    let mut failure = Failure::Unavailable;
    // The article and search have consumed two of four distinct GETs.
    for (url, quality) in pages.into_iter().filter(|(url, _)| *url != article).take(2) {
        let page = match get(&url) {
            Ok(body) => body,
            Err(err @ (Failure::Removed | Failure::Unavailable)) => {
                failure = err;
                continue;
            }
            Err(err) => return Err(err),
        };
        if let Some((s, e)) = target.episode {
            let selector = match site {
                BOLLY => format!("article h3 a{CLEAR}"),
                DRIVE => format!("h5:not([href]), h5 + * a{CLEAR}, h5 + * + * a{CLEAR}"),
                _ => format!("h4:not([href]), h4 + * a{CLEAR}"),
            };
            files.extend(episode_files(site, &links_from(&page, &selector)?, s, e, &quality));
        } else if site == DRIVE {
            for mut row in links_from(&page, &format!("a{CLEAR}"))? {
                if let [Some(_), label, ..] = row.as_mut_slice() {
                    let name = label.get_or_insert_with(String::new);
                    if !quality.is_empty() && self::quality(name).is_none() {
                        name.push(' ');
                        name.push_str(&quality);
                    }
                    files.push(row);
                }
            }
        } else {
            files.extend(links_from(&page, &format!("p > a{CLEAR}"))?);
        }
    }
    if files.is_empty() {
        return Err(failure);
    }
    direct::routed(site, scope, &files, links)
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
            header("Season 2"), anchor("/season-two/", "1080p"),
            header("Movie 720p"), anchor("/file-index/", "Watch"),
            anchor("https://foreign.example.org/file/", "Watch"),
            anchor("/file-index/", "Watch"),
            header("Trailer"), anchor("/clip/", "Watch"),
        ];
        assert_eq!(film_pages(&choices).unwrap(), [
            ("https://moviesdrive.forum/file-index/".into(), "720p".into()),
        ]);
        assert_eq!(film_pages(&[header("Film"), anchor("https://foreign.example.org/a", "Watch")]),
            Err(Failure::Permission));
    }

    #[test]
    fn sister_sites_require_the_production_country_not_the_audio_label() {
        let local = super::super::indian_production(&json!({"country":"Canada, India"}));
        assert!(ROG.eligible("movie", local));
        assert!(!VEGA.eligible("movie", local));
        let other = super::super::indian_production(&json!({"country":"Indonesia","language":"Hindi"}));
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
        assert_eq!(matched(DRIVE, result, "tt9100101").as_deref(), Ok("https://moviesdrive.forum/one/"));
        let anonymous = r#"{"hits":[{"document":{"permalink":"/one/"}}]}"#;
        assert_eq!(matched(DRIVE, anonymous, "tt9100101"), Err(Failure::Unavailable));
        assert_eq!(matched(VEGA, anonymous, "tt9100101").as_deref(), Ok("https://vegamovies.mq/one/"));
        assert_eq!(matched(VEGA, &result.replace("tt9100102", "tt9100101"), "tt9100101"), Err(Failure::Unavailable));
        assert_eq!(landing(ROG, "https://vegamovies.mq/one/"), Err(Failure::Permission));
        assert_eq!(landing(BOLLY, "/page/?id=123"), Err(Failure::Permission));
    }

    #[test]
    fn headings_bound_each_season_and_distinct_episode_mirrors() {
        let groups = [
            header("Season 02 720p"), anchor("/selected/", "Episodes"),
            header("Season 20 1080p"), anchor("/wrong/", "Episodes"),
            header("Season 02 480p"), anchor("https://foreign.example/other", "Episodes"),
        ];
        let pages = season_pages(BOLLY, &groups, 2).unwrap();
        assert_eq!(pages, [("https://bollyflix.frl/selected/".to_owned(), "720p".into())]);
        assert!(!matches_season("Season 02-03 1080p", 2));
        assert!(!matches_season("Season 02 Episodes 1 to 8", 2));
        let options = [
            header("Ep3"), anchor("/movie-a.mp4", "First"), anchor("/movie-b.mp4", "Second"),
            header("Ep30"), anchor("/wrong.mp4", "Third"),
        ];
        let files = episode_files(DRIVE, &options, 2, 3, "720p");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0][1].as_deref(), Some("First 720p"));
        assert_eq!(files[1][0].as_deref(), Some("/movie-b.mp4"));
        let options = [anchor("/one.mp4", "Episode 03"), anchor("/many.mp4", "Episode 03-07")];
        assert_eq!(episode_files(BOLLY, &options, 2, 3, "").len(), 1);
    }
}
