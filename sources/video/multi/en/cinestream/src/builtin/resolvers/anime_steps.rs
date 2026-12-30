// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1 CineStreamExtractors.invokeAnidb and invokeAnikoto.
//! Only for a host-approved steps handle. Four anonymous GETs at most.
//! Never recover a missing coordinate by taking a result or episode ordinal.
use super::anime_choices::Servers;
use super::{
    anime_direct as direct, anizone, get,
    mapped_anime::{self, ANIDB, document},
};
use omnira_source_sdk::{
    capabilities::Failure,
    host::{html, utilities},
    templates::playback::Links,
};
use serde_json::{Value, json};

pub(super) const ANIKOTO: &str = "https://anikototv.to";

struct Target<'a> {
    episode: u32,
    year: u32,
    variant: Option<&'a str>,
    server: Option<&'a str>,
}

impl<'a> Target<'a> {
    fn parse(provider: &str, id: &'a str) -> Result<Self, Failure> {
        let (native, tail) = id.split_once(":y").ok_or(Failure::Unsupported)?;
        let episode = direct::episode(native)?.ok_or(Failure::Unsupported)?;
        let mut fields = tail.split(':');
        let year = fields
            .next()
            .and_then(direct::positive)
            .filter(|n| (1888..=2199).contains(n))
            .ok_or(Failure::InvalidResponse)?;
        let variant = fields.next();
        let server = fields.next();
        let valid = match provider {
            "anidb" => {
                server.is_none()
                    && variant.is_none_or(|s| {
                        (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase())
                    })
            }
            "anikoto" => {
                variant.is_none_or(|s| matches!(s, "dub" | "sub" | "hsub"))
                    && server.is_none_or(|s| direct::code(s).is_some())
            }
            _ => false,
        };
        if !valid || fields.next().is_some() {
            return Err(Failure::InvalidResponse);
        }
        Ok(Self {
            episode,
            year,
            variant,
            server,
        })
    }
}

type Row = Vec<Option<String>>;

fn exact(title: &str, year: u32, rows: &[Row], db: bool) -> Result<String, Failure> {
    let mut matched = None;
    for row in rows {
        let [key, attr, image, text, published] = row.as_slice() else {
            return Err(Failure::InvalidResponse);
        };
        let Some(name) = attr.as_deref().or(image.as_deref()).or(text.as_deref()) else {
            continue;
        };
        if anizone::normalized(name).as_deref() != Some(title)
            || anizone::preview(name)
            || published
                .as_deref()
                .is_some_and(|s| direct::positive(s) != Some(year))
        {
            continue;
        }
        let raw = key.as_deref().ok_or(Failure::InvalidResponse)?;
        let value = if db {
            let path = raw.strip_prefix(ANIDB).unwrap_or(raw);
            if !path.starts_with('/')
                || path.contains("//")
                || path.len() > 512
                || !path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b))
            {
                return Err(Failure::Permission);
            }
            let (_, id) = path
                .trim_end_matches('/')
                .rsplit_once('-')
                .ok_or(Failure::InvalidResponse)?;
            direct::positive(id).ok_or(Failure::InvalidResponse)?;
            id
        } else {
            direct::code(raw).ok_or(Failure::InvalidResponse)?
        };
        if matched.replace(value).is_some_and(|old| old != value) {
            return Err(Failure::Unavailable);
        }
    }
    matched.map(str::to_owned).ok_or(Failure::Unavailable)
}

fn episode_id(doc: &Value, wanted: u32) -> Result<u32, Failure> {
    if !direct::clear(doc) {
        return Err(Failure::Unavailable);
    }
    let episodes = doc["episodes"]
        .as_array()
        .filter(|v| v.len() <= 4096)
        .ok_or(Failure::InvalidResponse)?;
    let mut selected = None;
    for row in episodes {
        if direct::number(&row["number"]) != Some(wanted) {
            continue;
        }
        if !direct::clear(row) {
            return Err(Failure::Unavailable);
        }
        let id = direct::number(&row["id"])
            .filter(|v| (1..=i32::MAX as u32).contains(v))
            .ok_or(Failure::InvalidResponse)?;
        if selected.replace(id).is_some_and(|old| old != id) {
            return Err(Failure::Stale);
        }
    }
    selected.ok_or(Failure::Unavailable)
}

fn database(
    title: &str,
    name: &str,
    target: &Target<'_>,
    links: &mut Links,
) -> Result<(), Failure> {
    let base = utilities::query(&format!("{ANIDB}/browse"), "q", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let url = format!(
        "{base}&type=&status=&season=&year={}&genres=&sort=order_top",
        target.year
    );
    let hits = utilities::html_rows(
        &get(&url)?,
        "div.anime-grid > a",
        &[
            ("", "href"),
            ("", "title"),
            ("img", "alt"),
            ("", ""),
            ("", "data-year"),
        ],
        128,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let id = exact(name, target.year, &hits, true)?;
    let doc = document(&format!("{ANIDB}/api/frontend/anime/{id}/episodes"))?;
    let selected = episode_id(&doc, target.episode)?;
    mapped_anime::anidb_episode(target.episode, selected, target.variant, links)
}

fn public_result(doc: &Value) -> Result<&Value, Failure> {
    if !direct::clear(doc) || !matches!(doc["status"].as_i64(), Some(1 | 200)) {
        return Err(Failure::Unavailable);
    }
    doc.get("result").ok_or(Failure::InvalidResponse)
}

fn episode_ids(raw: &str, target: &Target<'_>) -> Result<String, Failure> {
    let parts = utilities::html_rows(
        raw,
        "ul.ep-range li a[data-num][data-ids]",
        &[("", "data-num"), ("", "data-ids")],
        4096,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut selected = None;
    for row in &parts {
        let [Some(number), Some(ids)] = row.as_slice() else {
            continue;
        };
        if super::coordinate(number) != Some(target.episode) {
            continue;
        }
        if ids.len() > 128
            || ids.split(',').count() > 16
            || !ids.split(',').all(|id| direct::positive(id).is_some())
        {
            return Err(Failure::InvalidResponse);
        }
        if selected.replace(ids).is_some_and(|old| old != ids) {
            return Err(Failure::Stale);
        }
    }
    selected.cloned().ok_or(Failure::Unavailable)
}

fn server(raw: &str, target: &Target<'_>) -> Result<(String, String, &'static str), Failure> {
    let doc = html::Node::parse(raw).map_err(|_| Failure::InvalidResponse)?;
    let groups = doc
        .select("div.servers div.type")
        .map_err(|_| Failure::InvalidResponse)?;
    if groups.len() > 16 {
        return Err(Failure::InvalidResponse);
    }
    let mut options = std::collections::BTreeMap::new();
    for group in groups {
        let Some(kind) = group.attr("data-type").as_deref().and_then(direct::edition) else {
            continue;
        };
        if target.variant.is_some_and(|variant| variant != kind) {
            continue;
        }
        let nodes = group
            .select("ul li[data-link-id]")
            .map_err(|_| Failure::InvalidResponse)?;
        if nodes.len() > 32 {
            return Err(Failure::InvalidResponse);
        }
        for node in nodes {
            let label = node.text();
            let Some(name) = direct::code(label.trim()) else {
                continue;
            };
            if target.server.is_some_and(|v| v != name) || anizone::preview(name) {
                continue;
            }
            let Some(id) = node.attr("data-link-id") else {
                continue;
            };
            // Only a plain public numeric link id is a query coordinate.
            if direct::positive(&id).is_none() {
                continue;
            }
            let priority = match kind {
                "sub" => 0,
                "hsub" => 1,
                _ => 2,
            };
            if let Some(old) = options.insert((priority, name.to_owned(), kind), id.clone())
                && old != id
            {
                return Err(Failure::Stale);
            }
        }
    }
    let ((_, name, kind), id) = options.into_iter().next().ok_or(Failure::Unavailable)?;
    Ok((id, name, kind))
}

fn koto(
    title: &str,
    name: &str,
    target: &Target<'_>,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    let base = utilities::query(&format!("{ANIKOTO}/filter"), "keyword", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let url = format!(
        "{base}&type=&year%5B%5D={}&ep_min=&ep_max=&sort=default",
        target.year
    );
    let rows = utilities::html_rows(
        &get(&url)?,
        "div.tip.ani[data-tip]",
        &[
            ("", "data-tip"),
            ("", "title"),
            ("img", "alt"),
            ("", ""),
            ("", "data-year"),
        ],
        128,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let tip = exact(name, target.year, &rows, false)?;
    // Preserve the reference's empty field. Do not obtain or synthesize
    // verification material, AJAX headers or an extractor session.
    let listing = document(&format!("{ANIKOTO}/ajax/episode/list/{tip}?vrf="))?;
    let ids = episode_ids(
        public_result(&listing)?
            .as_str()
            .ok_or(Failure::InvalidResponse)?,
        target,
    )?;
    let servers = document(&format!("{ANIKOTO}/ajax/server/list?servers={ids}"))?;
    let (id, name, edition) = server(
        public_result(&servers)?
            .as_str()
            .ok_or(Failure::InvalidResponse)?,
        target,
    )?;
    let file = document(&format!("{ANIKOTO}/ajax/server?get={id}"))?;
    let row = public_result(&file)?;
    if !direct::clear(row) || !super::film::public(&file) || !super::film::public(row) {
        return Err(Failure::Unavailable);
    }
    let url = row["url"].as_str().ok_or(Failure::Unavailable)?;
    let filename = url
        .split('?')
        .next()
        .and_then(|s| s.rsplit('/').next())
        .unwrap_or_default();
    if !direct::same_episode(filename, Some(target.episode)) {
        return Err(Failure::Stale);
    }
    let until = super::film::deadline(&[&file, row])?;
    if options.offer(
        url,
        target.episode,
        Some(&name),
        Some(edition),
        until,
        row["quality"].as_str(),
    ) {
        return Err(Failure::Unavailable);
    }
    let id = direct::media_id(url).ok_or(Failure::Unavailable)?;
    super::collect(
        &[json!({"id":id,"url":url,"server":name,"edition":edition,
        "title":filename,"expiresAt":until})],
        &[],
        links,
    )
}

pub(super) fn resolve(
    provider: &str,
    id: &str,
    title: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    selected(provider, id, title, links, &mut Servers::default())
}

pub(super) fn selected(
    provider: &str,
    id: &str,
    title: &str,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    if !crate::STEPS.supported() {
        return Err(Failure::Unsupported);
    }
    let target = Target::parse(provider, id)?;
    let name = anizone::normalized(title)
        .filter(|_| !anizone::preview(title))
        .ok_or(Failure::InvalidResponse)?;
    match provider {
        "anidb" => database(title, &name, &target, links),
        "anikoto" => koto(title, &name, &target, links, options),
        _ => Err(Failure::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(id: &str, year: &str) -> Row {
        vec![
            Some(id.into()),
            Some("River Light".into()),
            None,
            None,
            Some(year.into()),
        ]
    }

    #[test]
    fn catalog_selection_rejects_ambiguous_titles_and_cross_site_links() {
        let first = hit("/anime/river-light-81", "2025");
        let other = hit("/anime/river-light-82", "2021");
        assert_eq!(
            exact("river light", 2025, &[other, first.clone()], true).unwrap(),
            "81"
        );
        assert!(
            exact(
                "river light",
                2025,
                &[first, hit("/anime/remake-83", "2025")],
                true
            )
            .is_err()
        );
        assert!(
            exact(
                "river light",
                2025,
                &[hit("//elsewhere.example.org/show-2", "2025")],
                true
            )
            .is_err()
        );
        assert!(exact("river light", 2025, &[hit("22?next=3", "2025")], false).is_err());
    }

    #[test]
    fn episode_rows_are_matched_by_number_even_after_reordering() {
        let episodes =
            json!({"episodes":[{"id":13,"number":3},{"id":11,"number":1},{"id":12,"number":2}]});
        assert_eq!(episode_id(&episodes, 2).unwrap(), 12);
        assert!(episode_id(&json!({"episodes":[{"id":22}]}), 1).is_err());
        assert!(matches!(
            episode_id(
                &json!({"episodes":[{"id":11,"number":2},{"id":12,"number":2}]}),
                2
            ),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn a_year_and_canonical_native_episode_are_mandatory() {
        let dub = Target::parse("anikoto", "kitsu:42:2:y2025:dub:North").unwrap();
        assert_eq!(
            (dub.episode, dub.year, dub.variant, dub.server),
            (2, 2025, Some("dub"), Some("North"))
        );
        for invalid in [
            "kitsu:42:2",
            "kitsu:42:y2025",
            "kitsu:42:0:y2025",
            "kitsu:42:2:y0001",
            "kitsu:42:2:y2025:dub:abc&test",
            "kitsu:42:2:y2025:ja:xyz",
        ] {
            assert!(Target::parse("anikoto", invalid).is_err());
        }
    }
}
