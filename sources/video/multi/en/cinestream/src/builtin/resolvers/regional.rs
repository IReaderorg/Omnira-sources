// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream v487, 13903aa1. See NOTICE.
//! Public, direct branches only. A search result identifies an article;
//! neither an article nor a host wrapper is a playable rendition.
mod akwam;
mod articles;
mod buttons;
mod direct;
mod domains;
mod fibwatch;
mod hdhub;
mod mod_pages;
mod steps;
#[cfg(test)]
mod tests;
mod ultra;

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
    origin: "https://new7.skymovieshd.clinic",
};
const MLS: Site = Site {
    key: "mlsbd",
    name: "MLSBD",
    origin: "https://mlsbd.co",
};
const BOLLY: Site = Site {
    key: "bollyflix",
    name: "Bollyflix",
    origin: "https://new.bollyflix.ng",
};
const AKWAM: Site = Site {
    key: "akwam",
    name: "Akwam",
    origin: "https://ak.sv",
};
const VEGA: Site = Site {
    key: "vegamovies",
    name: "VegaMovies",
    origin: "https://1vegamovies.shop",
};
const ROG: Site = Site {
    key: "rogmovies",
    name: "RogMovies",
    origin: "https://rogmovies.hair",
};
const DRIVE: Site = Site {
    key: "moviesdrive",
    name: "MoviesDrive",
    origin: "https://new8.moviesdrive.cyou",
};
const TOP: Site = Site {
    key: "topmovies",
    name: "TopMovies",
    origin: "https://moviesleech.club",
};
pub(super) const MOD: Site = Site {
    key: "moviesmod",
    name: "Moviesmod",
    origin: "https://moviesmod.ceo",
};
pub(super) const SITES: [Site; 16] = [
    SKY,
    MLS,
    BOLLY,
    AKWAM,
    VEGA,
    ROG,
    DRIVE,
    ultra::SITE,
    fibwatch::SITE,
    articles::MOVIES4U,
    articles::UHD,
    TOP,
    MOD,
    hdhub::SITE,
    buttons::ZINK,
    buttons::DUDE,
];

/// Native CineStream chooses between VegaMovies and RogMovies from the
/// production country, never a display language or the user's location.
pub(super) fn indian_production(meta: &Value) -> Option<bool> {
    let country = meta["country"].as_str()?.trim();
    if country.is_empty() || country.len() > 512 || country.chars().any(char::is_control) {
        return None;
    }
    if country
        .split([',', ';', '/', '|'])
        .any(|s| s.trim().eq_ignore_ascii_case("India"))
    {
        return Some(true);
    }
    if country.split([',', ';', '/', '|']).any(|s| {
        let part = s.trim().to_ascii_lowercase();
        part.len() < 3
            || matches!(part.as_str(), "unknown" | "null" | "n/a")
            || part.split_whitespace().any(|w| w == "india")
    }) {
        return None;
    }
    Some(false)
}

impl Site {
    /// The root to contact. Starts as the built-in `origin` and moves to
    /// the address in CSX's public list once a lookup there has failed.
    pub(super) fn base(self) -> &'static str {
        domains::base(self)
    }

    pub(super) fn needs_title(self) -> bool {
        matches!(
            self,
            SKY | MLS
                | AKWAM
                | ultra::SITE
                | fibwatch::SITE
                | articles::MOVIES4U
                | articles::UHD
                | buttons::ZINK
                | hdhub::SITE
        )
    }

    pub(super) fn eligible(self, kind: &str, india: Option<bool>) -> bool {
        match self {
            VEGA | MOD | ultra::SITE | articles::UHD => kind == "anime" || india == Some(false),
            ROG | TOP => kind != "anime" && india == Some(true),
            _ => true,
        }
    }

    pub(super) fn stepped(self, kind: &str) -> bool {
        matches!(
            self,
            AKWAM
                | VEGA
                | ROG
                | DRIVE
                | TOP
                | MOD
                | buttons::ZINK
                | buttons::DUDE
                | fibwatch::SITE
                | articles::MOVIES4U
                | hdhub::SITE
        ) || self == BOLLY && kind != "movie"
    }

    pub(super) fn supports(self, kind: &str) -> bool {
        if self == fibwatch::SITE {
            return kind == "movie" && crate::STEPS.supported();
        }
        if matches!(self, articles::MOVIES4U | buttons::ZINK | buttons::DUDE) {
            return matches!(kind, "movie" | "series" | "anime") && crate::STEPS.supported();
        }
        if matches!(self, ultra::SITE | articles::UHD) {
            return matches!(kind, "movie" | "series" | "anime")
                && omnira_regional_video::routing::ROUTING.supported();
        }
        let branch = match kind {
            "movie" => self != DRIVE || omnira_regional_video::routing::ROUTING.supported(),
            "series" => self != MLS,
            "anime" => matches!(self, VEGA | BOLLY | DRIVE | MOD),
            _ => false,
        };
        branch && (!self.stepped(kind) || crate::STEPS.supported())
    }
}

fn year(value: &str) -> bool {
    value.len() == 4 && !value.starts_with('0') && value.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn split_title(value: &str) -> Option<(&str, &str)> {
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

impl ImdbTarget<'_> {
    // A selected IMDb response can omit coordinates. Any markers that
    // accompany its files must still refer to this exact selection.
    pub(in crate::builtin) fn permits_media(&self, label: &str, path: &str) -> bool {
        self.episode
            .map_or(Scope::Film, |(s, e)| Scope::Episode(s, e))
            .permits(label, path)
    }
}

fn pair(value: &str) -> Option<(u32, u32)> {
    let (season, episode) = value.strip_prefix('s')?.split_once(['e', 'x'])?;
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
        (Some((s, e)), [tag])
            if tag
                .strip_prefix("season")
                .or_else(|| tag.strip_prefix('s'))
                .and_then(coordinate)
                == Some(s) =>
        {
            Some(Scope::Season(s, e))
        }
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
    let path = match href.strip_prefix(site.base()) {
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
    Ok(format!("{}{prefix}{slug}{suffix}", site.base()))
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
    let hits = if matches!(site, BOLLY | TOP | MOD) {
        let query = match (site, target.episode) {
            (MOD, Some((season, _))) => format!("{}%20{season}", target.imdb),
            _ => target.imdb.to_owned(),
        };
        let selector = if site == BOLLY {
            "div > article > a"
        } else {
            "#content_box article > a"
        };
        rows(
            &super::get(&format!("{}/search/{query}", site.base()))?,
            &format!("{selector}{}", steps::CLEAR),
            &[("", ""), ("", "href")],
        )?
    } else {
        let title = title.ok_or(Failure::Permission)?;
        let (name, _) = split_title(title).ok_or(Failure::InvalidResponse)?;
        if preview(name) || direct::excluded(name) {
            return Err(Failure::Unavailable);
        }
        if site == SKY {
            let search = utilities::query(&format!("{}/search.php", site.base()), "search", title)
                .map_err(|_| Failure::InvalidResponse)?;
            rows(
                &super::get(&format!("{search}&cat=All"))?,
                "div.L a[href], div.Fmvideo a[href], div.Let a[href]",
                &[("", ""), ("", "href")],
            )?
        } else {
            // Use the site's normal search so a guessed post slug or a
            // cross-origin redirect can never stand in for a matching work.
            let search = utilities::query(&format!("{}/", site.base()), "s", name)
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
    super::film::direct(routed(provider, kind, id, links)?)
}

pub(super) fn routed(
    provider: &str,
    kind: &str,
    id: &str,
    links: &mut Links,
) -> Result<super::film::Choices, Failure> {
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
    use crate::builtin::unreachable_site;
    unreachable_site::clear();
    match lookup_at(site, kind, &target, title.clone(), links) {
        // A moved site answers on its old root with a connection failure,
        // a redirect, a missing page or a server error. Retry once on the
        // root named by the public list. A page that simply lacks the
        // title keeps its own error and costs no extra request.
        Err(error) => {
            if unreachable_site::take(site.base()) && domains::refresh(site) {
                // This collector belongs to the selected server alone.
                // Drop anything the failed attempt collected on the old root.
                *links = Links::default();
                lookup_at(site, kind, &target, title, links)
            } else {
                Err(error)
            }
        }
        other => other,
    }
}

fn lookup_at(
    site: Site,
    kind: &str,
    target: &ImdbTarget<'_>,
    title: Option<String>,
    links: &mut Links,
) -> Result<super::film::Choices, Failure> {
    if matches!(site, buttons::ZINK | buttons::DUDE) {
        return buttons::resolve(site, kind, target, title.as_deref(), links);
    }
    if site == AKWAM {
        akwam::resolve(target, title.as_deref().ok_or(Failure::Permission)?, links)?;
        return super::film::Choices::default().finish(true);
    }
    if site == ultra::SITE {
        return ultra::resolve(target, title.as_deref().ok_or(Failure::Permission)?);
    }
    if site == fibwatch::SITE {
        return fibwatch::resolve(target, title.as_deref().ok_or(Failure::Permission)?, links);
    }
    if site == hdhub::SITE {
        return hdhub::resolve(
            kind,
            target,
            title.as_deref().ok_or(Failure::Permission)?,
            links,
        );
    }
    if matches!(site, articles::UHD | articles::MOVIES4U) {
        return articles::resolve(
            site,
            kind,
            target,
            title.as_deref().ok_or(Failure::Permission)?,
            links,
        );
    }
    if site.stepped(kind) && (site != BOLLY || target.episode.is_some()) {
        return steps::resolve(site, kind, target, links);
    }
    let article = lookup(site, target, title.as_deref())?;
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
        "div.Bolly > a"
    } else if site == MLS {
        let sections = rows(&html, ".post-section-title.download", &[("", "")])?;
        if !text(&sections)?.eq_ignore_ascii_case("Download Now") {
            return Err(Failure::Unavailable);
        }
        ".post-content .post-section-title:not([href]), .post-content p > a.Dbtn:not(.watch)"
    } else {
        "div.thecontent.clearfix > h5:not([href]), div.thecontent.clearfix > h5:not([href]) + * a"
    };
    let selector = format!("{selector}{}", steps::CLEAR);
    let media = rows(
        &html,
        &selector,
        &[("", "href"), ("", ""), ("", "hreflang"), ("", "type")],
    )?;
    direct::routed(site, kind, scope, &media, links)
}
