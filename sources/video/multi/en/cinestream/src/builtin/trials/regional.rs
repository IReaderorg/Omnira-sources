// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream v487, 13903aa1, p_skymovies / p_mlsbd / p_bollyflix.
//! Public, direct branches only. A search result identifies an article;
//! neither an article nor a host wrapper is a playable rendition.
mod akwam;
mod direct;
#[cfg(test)]
mod tests;

use super::{
    ImdbTarget,
    anizone::{normalized, preview},
    coordinate,
};
use crate::catalog;
use direct::emit;
use omnira_source_sdk::{
    capabilities::Failure,
    host::{settings, utilities},
    templates::playback::Links,
};
use serde_json::Value;

type Row = Vec<Option<String>>;
type Episode = Option<(u32, u32)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Site {
    pub(super) key: &'static str,
    pub(super) name: &'static str,
    pub(super) origin: &'static str,
}

// Fixed public roots from the local provider references in NOTICE. Never
// fetch CSX's mutable URL list, probe mirrors or silently switch domains.
const SKY: Site = Site {
    key: "skymovies",
    name: "SkyMovies",
    origin: "https://new6.skymovieshd.clinic",
};
const MLS: Site = Site {
    key: "mlsbd",
    name: "MLSBD",
    origin: "https://mlsbd.co",
};
const BOLLY: Site = Site {
    key: "bollyflix",
    name: "Bollyflix",
    origin: "https://bollyflix.frl",
};
const AKWAM: Site = Site {
    key: "akwam",
    name: "Akwam",
    origin: "https://ak.sv",
};
pub(super) const SITES: [Site; 4] = [SKY, MLS, BOLLY, AKWAM];

impl Site {
    pub(super) fn needs_title(self) -> bool {
        self != BOLLY
    }

    pub(super) fn supports(self, kind: &str) -> bool {
        if self == AKWAM && !crate::STEPS.supported() {
            return false;
        }
        kind == "movie" || matches!(self, SKY | AKWAM) && kind == "series"
    }
}

fn year(value: &str) -> bool {
    value.len() == 4 && !value.starts_with('0') && value.bytes().all(|b| b.is_ascii_digit())
}

fn split_title(value: &str) -> Option<(&str, &str)> {
    let (name, date) = value.strip_suffix(')')?.rsplit_once(" (")?;
    (year(date) && !name.is_empty() && name.trim() == name).then_some((name, date))
}

// Keep the public lookup label separate from the immutable IMDb handle.
// Do not present a guessed release year or an alternate localized alias.
pub(super) fn public_title(meta: &Value) -> Option<String> {
    let name = catalog::field(&meta["name"]).or_else(|| catalog::field(&meta["title"]))?;
    let lower = name.to_ascii_lowercase();
    if name.len() > 256
        || name.contains('\\')
        || !name.chars().any(char::is_alphanumeric)
        || ["//", "http:", "https:", "www."]
            .iter()
            .any(|token| lower.contains(token))
        || preview(name)
        || direct::excluded(name)
    {
        return None;
    }
    let release = catalog::field(&meta["releaseInfo"])
        .and_then(|v| v.split(['-', '–', '—']).next())
        .map(str::trim)
        .filter(|v| year(v));
    let raw = match &meta["year"] {
        Value::String(value) => value.trim().to_owned(),
        Value::Number(n) => n.as_u64()?.to_string(),
        Value::Null => release?.to_owned(),
        _ => return None,
    };
    if !year(&raw) || release.is_some_and(|v| v != raw) {
        return None;
    }
    if let Some((_, old)) = split_title(name) {
        return (old == raw).then(|| name.to_owned());
    }
    let value = format!("{name} ({raw})");
    (value.len() <= 256).then_some(value)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    Film,
    Season(u32, u32),
    Episode(u32, u32),
}

fn pair(value: &str) -> Option<(u32, u32)> {
    let (season, episode) = value.strip_prefix('s')?.split_once('e')?;
    Some((coordinate(season)?, coordinate(episode)?))
}

// Resolve only a unique, complete title + year. A season page additionally
// requires explicit episode labels on individual media and subtitle links.
fn heading(title: &str, raw: &str, episode: Episode) -> Option<Scope> {
    if raw.len() > 512 || preview(raw) || direct::excluded(raw) {
        return None;
    }
    let value = normalized(raw.split("||").next()?)?;
    let value = value.strip_prefix("download ").unwrap_or(&value);
    let requested = normalized(title)?;
    let tail = value.strip_prefix(requested.as_str())?;
    if !tail.is_empty() && !tail.starts_with(' ') {
        return None;
    }
    let words: Vec<_> = tail
        .split_whitespace()
        .filter(|word| !direct::delivery_word(word))
        .collect();
    match (episode, words.as_slice()) {
        (None, []) => Some(Scope::Film),
        (Some((s, e)), [tag]) if pair(tag) == Some((s, e)) => Some(Scope::Episode(s, e)),
        (Some((s, e)), ["season", n]) if coordinate(n) == Some(s) => Some(Scope::Season(s, e)),
        (Some((s, e)), ["season", n, "episode", m])
            if coordinate(n) == Some(s) && coordinate(m) == Some(e) =>
        {
            Some(Scope::Episode(s, e))
        }
        _ => None,
    }
}

// Do not use arbitrary URL resolution for the second GET. Accept only a
// local article slug, with no query, credentials, escapes or redirect target.
fn page_url(site: Site, href: &str) -> Result<String, Failure> {
    let path = match href.strip_prefix(site.origin) {
        Some(path) if path.starts_with('/') => path,
        Some(_) => return Err(Failure::Permission),
        None => href,
    };
    let (prefix, slug) = if site == SKY {
        let slug = path
            .strip_prefix("/movie/")
            .or_else(|| path.strip_prefix("movie/"))
            .and_then(|p| p.strip_suffix(".html"))
            .ok_or(Failure::Permission)?;
        ("/movie/", slug)
    } else {
        let slug = path.strip_prefix('/').ok_or(Failure::Permission)?;
        let slug = slug.strip_suffix('/').unwrap_or(slug);
        ("/", slug)
    };
    if slug.is_empty()
        || slug.len() > 512
        || slug.starts_with('.')
        || slug.contains("..")
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || matches!(
            slug,
            "wp-admin" | "wp-login.php" | "login" | "logout" | "search"
        )
    {
        return Err(Failure::Permission);
    }
    let suffix = if site == SKY {
        ".html"
    } else if path.ends_with('/') {
        "/"
    } else {
        ""
    };
    Ok(format!("{}{prefix}{slug}{suffix}", site.origin))
}

fn article(
    site: Site,
    title: Option<&str>,
    episode: Episode,
    rows: &[Row],
) -> Result<String, Failure> {
    let mut selected = None;
    for row in rows {
        let [label, Some(href)] = row.as_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        if text.len() > 512
            || preview(text)
            || direct::excluded(text)
            || title.is_some_and(|name| heading(name, text, episode).is_none())
        {
            continue;
        }
        let candidate = page_url(site, href)?;
        if selected.as_ref().is_some_and(|old| *old != candidate) {
            return Err(Failure::Unavailable);
        }
        selected = Some(candidate);
    }
    selected.ok_or(Failure::Unavailable)
}

fn imdb(expected: &str, rows: &[Row]) -> Result<(), Failure> {
    // Titles and release years narrow the search. Require the immutable
    // selection to be independently confirmed before exposing any tracks.
    if rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    for row in rows {
        let [Some(href)] = row.as_slice() else {
            return Err(Failure::InvalidResponse);
        };
        let id = ["https://www.imdb.com/title/", "https://imdb.com/title/"]
            .iter()
            .find_map(|root| href.strip_prefix(root))
            .and_then(|v| v.split(['?', '#']).next())
            .map(|path| path.strip_suffix('/').unwrap_or(path));
        if id != Some(expected) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn rows(html: &str, selector: &str, fields: &[(&str, &str)]) -> Result<Vec<Row>, Failure> {
    utilities::html_rows(html, selector, fields, 128).map_err(|_| Failure::InvalidResponse)
}

fn text(rows: &[Row]) -> Result<&str, Failure> {
    let [row] = rows else {
        return Err(Failure::Unavailable);
    };
    let [Some(text)] = row.as_slice() else {
        return Err(Failure::InvalidResponse);
    };
    Ok(text)
}

fn lookup(site: Site, target: &ImdbTarget<'_>, title: Option<&str>) -> Result<String, Failure> {
    let hits = if site == BOLLY {
        let search = format!("{}/search/{}", site.origin, target.imdb);
        rows(
            &super::get(&search)?,
            "div > article > a[href]",
            &[("", ""), ("", "href")],
        )?
    } else {
        let title = title.ok_or(Failure::Permission)?;
        let (name, _) = split_title(title).ok_or(Failure::InvalidResponse)?;
        if preview(name) || direct::excluded(name) {
            return Err(Failure::Unavailable);
        }
        if site == SKY {
            let search = utilities::query(&format!("{}/search.php", site.origin), "search", title)
                .map_err(|_| Failure::InvalidResponse)?;
            rows(
                &super::get(&format!("{search}&cat=All"))?,
                "div.L a[href], div.Fmvideo a[href], div.Let a[href]",
                &[("", ""), ("", "href")],
            )?
        } else {
            // Use the site's normal search so a guessed post slug or a
            // cross-origin redirect can never stand in for a matching work.
            let search = utilities::query(&format!("{}/", site.origin), "s", name)
                .map_err(|_| Failure::InvalidResponse)?;
            rows(
                &super::get(&search)?,
                "div.single-post",
                &[
                    ("h2.post-title", ""),
                    ("div.thumb a[href], div.post-desc a[href]", "href"),
                ],
            )?
        }
    };
    article(site, title, target.episode, &hits)
}

pub(super) fn resolve(
    provider: &str,
    kind: &str,
    id: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    let site = SITES
        .into_iter()
        .find(|s| s.key == provider && s.supports(kind))
        .ok_or(Failure::Unsupported)?;
    let target = ImdbTarget::parse(id)
        .filter(|t| t.supports(kind))
        .ok_or(Failure::InvalidResponse)?;
    let title = if site.needs_title() {
        Some(settings::get("playback.title").ok_or(Failure::Permission)?)
    } else {
        None
    };
    if site == AKWAM {
        return akwam::resolve(&target, title.as_deref().ok_or(Failure::Permission)?, links);
    }
    let article = lookup(site, &target, title.as_deref())?;
    let html = super::get(&article)?;
    let ids = rows(&html, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?;
    imdb(target.imdb, &ids)?;
    let scope = if let Some(name) = title {
        let selector = if site == SKY {
            "title"
        } else {
            ".single-post-title"
        };
        let titles = rows(&html, selector, &[("", "")])?;
        heading(&name, text(&titles)?, target.episode).ok_or(Failure::Stale)?
    } else {
        Scope::Film
    };
    let selector = if site == SKY {
        "div.Bolly > a[href]"
    } else if site == MLS {
        let sections = rows(&html, ".post-section-title.download", &[("", "")])?;
        if !text(&sections)?.eq_ignore_ascii_case("Download Now") {
            return Err(Failure::Unavailable);
        }
        ".post-content .post-section-title:not([href]), .post-content p > a.Dbtn[href]:not(.watch)"
    } else {
        "div.thecontent.clearfix > h5:not([href]), div.thecontent.clearfix > h5:not([href]) + * a[href]"
    };
    let selector = format!(
        "{selector}:not([onclick]):not([data-drm]):not([data-headers]):not([data-referer]):not([data-license]):not([data-trailer]):not([data-preview]):not([data-cookie]):not([data-key])"
    );
    let media = rows(
        &html,
        &selector,
        &[("", "href"), ("", ""), ("", "hreflang"), ("", "type")],
    )?;
    emit(site, scope, &media, links)
}
