// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX v487 invokeDudefilms and invokeZinkmovies. Follow only literal
//! public directories on the selected origin. No link generation or relays.
use super::super::{film::Choices, get};
use super::{
    Failure, ImdbTarget, Links, Scope, Site, direct, imdb, normalized, rows, split_title, steps,
};
use omnira_source_sdk::simple::encode_query_component;

pub(super) const DUDE: Site = Site {
    key: "dudefilms",
    name: "Dudefilms",
    origin: "https://dudefilms.eat",
};
pub(super) const ZINK: Site = Site {
    key: "zinkmovies",
    name: "Zinkmovies",
    origin: "https://new6.zinkmovies.mobi",
};

fn public(text: &str) -> bool {
    !text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "private" | "protected" | "premium" | "locked" | "login" | "token" | "unlock"
            )
        })
}

fn controls(body: &str, selector: &str) -> Result<Vec<super::Row>, Failure> {
    let mut buttons = steps::links_from(body, selector)?;
    buttons.retain(
        |row| matches!(row.as_slice(), [Some(url),Some(text),..] if public(url) && public(text)),
    );
    Ok(buttons)
}

fn article(site: Site, target: &ImdbTarget<'_>, title: Option<&str>) -> Result<String, Failure> {
    let hits = if site == DUDE {
        let url = format!("{}/?s={}", site.origin, target.imdb);
        rows(
            &get(&url)?,
            &format!("a.simple-grid-grid-post-thumbnail-link{}", steps::CLEAR),
            &[("", "href")],
        )?
    } else {
        let (name, year) = title.and_then(split_title).ok_or(Failure::Permission)?;
        let query = encode_query_component(&format!("{name} {year}"));
        let url = format!("{}/?s={query}", site.origin);
        let tag = if target.episode.is_some() {
            "tvshows"
        } else {
            "movies"
        };
        let expected = normalized(name).ok_or(Failure::Permission)?;
        rows(&get(&url)?, &format!("div.result-item article:has(span.{tag})"),
            &[(&format!("div.title a{}", steps::CLEAR), "href"), ("div.title a", ""), ("span.year", "")])?
            .into_iter()
            .filter(|row| matches!(row.as_slice(), [_, Some(label), Some(date)] if date.trim() == year && normalized(label).as_ref() == Some(&expected)))
            .collect()
    };
    let mut selected = None;
    for row in hits {
        let Some(Some(link)) = row.first() else {
            continue;
        };
        if !public(link) {
            continue;
        }
        let url = steps::landing(site, link)?;
        if selected.as_ref().is_some_and(|old| old != &url) {
            return Err(Failure::Unavailable);
        }
        selected = Some(url);
    }
    selected.ok_or(Failure::Unavailable)
}

fn directories(
    site: Site,
    target: &ImdbTarget<'_>,
    body: &str,
) -> Result<Vec<(String, String)>, Failure> {
    let selector = match (site, target.episode) {
        (DUDE, None) => "a.maxbutton",
        (DUDE, Some(_)) => "h4:not([href]), h4 + p a",
        _ => {
            "div.wp-content > .lgtagmessage:not([href]), div.wp-content > .movie-button-container a.movie-simple-button"
        }
    };
    let mut pages = Vec::new();
    let mut foreign = false;
    let mut active = target.episode.is_none().then(String::new);
    for row in steps::links_from(body, &format!("{selector}{}", steps::CLEAR))? {
        let [href, Some(label), ..] = row.as_slice() else {
            continue;
        };
        let Some(href) = href else {
            active = target
                .episode
                .filter(|(s, _)| public(label) && steps::matches_season(label, *s))
                .map(|_| steps::delivery_hint(label, ""));
            continue;
        };
        let Some(hint) = active.as_deref() else {
            continue;
        };
        let allowed = match target.episode {
            Some((s, _)) => steps::index_control(site, s, label, href),
            None => Scope::Film.permits(label, href),
        };
        if allowed && public(label) && public(href) {
            steps::add_page(
                site,
                href,
                &steps::delivery_hint(label, hint),
                &mut pages,
                &mut foreign,
            );
        }
    }
    steps::finish_pages(pages, foreign)
}

pub(super) fn resolve(
    site: Site,
    kind: &str,
    target: &ImdbTarget<'_>,
    title: Option<&str>,
    links: &mut Links,
) -> Result<Choices, Failure> {
    let article = article(site, target, title)?;
    let body = get(&article)?;
    imdb(
        target.imdb,
        &rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    // invokeZinkmovies passes these links to getZinkLinks. Only already
    // public media and independently recognized extractor URLs qualify.
    if site == ZINK && target.episode.is_none() {
        let selector = format!(
            "div.wp-content div.movie-button-container a.movie-simple-button{}",
            steps::CLEAR
        );
        let buttons = controls(&body, &selector)?;
        return direct::routed(site, kind, Scope::Film, &buttons, links);
    }
    let pages = directories(site, target, &body)?;
    let selector = if site == DUDE {
        "a.maxbutton"
    } else {
        "a.maxbutton-download-now"
    };
    let selector = format!("{selector}{}", steps::CLEAR);
    let mut files = Vec::new();
    let mut error = Failure::Unavailable;
    for (url, hint) in pages.into_iter().filter(|(u, _)| *u != article).take(2) {
        match get(&url).and_then(|html| controls(&html, &selector)) {
            Ok(mut buttons) => {
                for row in &mut buttons {
                    if let [Some(href), Some(label), None, _] = row.as_mut_slice()
                        && !href.ends_with(".vtt")
                        && !href.ends_with(".srt")
                    {
                        *label = steps::with_delivery(label, &hint);
                    }
                }
                files.extend(buttons);
            }
            Err(e @ (Failure::Removed | Failure::Unavailable | Failure::InvalidResponse)) => {
                error = e
            }
            Err(e) => {
                error = e;
                break;
            }
        }
    }
    if files.is_empty() {
        return Err(error);
    }
    let scope = target
        .episode
        .map_or(Scope::Film, |(s, e)| Scope::Season(s, e));
    direct::routed(site, kind, scope, &files, links)
}
