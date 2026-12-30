// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
#[path = "../../showtv/src/html.rs"]
mod html;
#[path = "../../minikacocuk/src/turkish.rs"]
mod turkish;
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.tr.dmax";
const PROVIDER: &str = "dmax";
const NAME: &str = "DMAX Türkiye";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.dmax.com.tr"];
const DESCRIPTION: &str = "DMAX Türkiye programları ve yayımlanmış belgesel bölümleri.";

const LINKS: Option<catalog::Links> = Some(resolve);
use html::{card, details, number, path, rows, value};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeMap;
const SECTIONS: &[(&str, &str)] = &[
    ("shows", "Programlar"),
    ("belgesel", "Belgesel"),
    ("zorlu-isler", "Zorlu İşler"),
    ("nasil-yapiliyor", "Nasıl Yapılıyor?"),
    ("dogayla-ic-ice", "Doğayla İç İçe"),
    ("turbo", "Turbo"),
    ("spor", "Spor"),
    ("a-z", "Tüm Programlar (A-Z)"),
];

fn kind(_: &str) -> &'static str {
    "series"
}
fn identify(key: &str) -> Result<&str, Failure> {
    if !direct::slug(key, 94)
        || matches!(
            key,
            "arama" | "yayin-akisi" | "canli-yayin" | "blog" | "kesfet" | "ajax" | "player"
        )
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}
fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let found = html::card_rows(
        body,
        "a[href]:not([onclick*='HEADER_ELEMENTS'])",
        &[
            ("", "href"),
            ("img", "alt"),
            ("", "title"),
            ("img", "src"),
            ("img", "data-src"),
            ("img", "data-original"),
            ("img", "data-lazy-src"),
        ],
    )?;
    Ok(found
        .iter()
        .filter_map(|(row, image)| {
            // A published poster is evidence of a programme card. It
            // need not be authorized for display to keep the programme.
            if image.is_none()
                && !row[3..]
                    .iter()
                    .flatten()
                    .any(|url| url.trim().starts_with("https://"))
            {
                return None;
            }
            let route = path(row.first()?.as_deref()?.split('?').next()?)?;
            card(route, value(row, &[1, 2])?, image.clone())
        })
        .collect())
}
fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let url = match search {
        Some(q) => format!("/arama?sorgu={}", encode_query_component(q)),
        None if section == "shows" => "/".to_owned(),
        None => format!("/kesfet/{section}"),
    };
    let mut page = html::listing(vec![url], search, false)?;
    if let Some(q) = search {
        let needle = turkish::fold(q);
        page.books
            .retain(|item| turkish::fold(&item.title).contains(&needle));
    }
    Ok(page)
}

fn coordinates(route: &str) -> Option<(&str, u32, u32)> {
    let (work, entry) = route.split_once('/')?;
    identify(work).ok()?;
    if entry.contains('/') || html::preview(entry) || path(&format!("/{route}")) != Some(route) {
        return None;
    }
    let (prefix, rest) = entry.split_once("-sezon-")?;
    let (ep, tail) = rest.split_once("-bolum")?;
    if !tail.is_empty() && !tail.starts_with('-') {
        return None;
    }
    Some((work, number(prefix.rsplit('-').next()?)?, number(ep)?))
}

type Index = BTreeMap<(u32, u32), direct::Item>;
fn append(entries: &mut Index, key: &str, doc: &str) -> Result<usize, Failure> {
    let start = entries.len();
    for row in rows(
        doc,
        "a[href*='-sezon-']",
        &[("", "href"), (".item-meta-title", ""), ("", "")],
    )? {
        let Some(route) = row.first().and_then(Option::as_deref).and_then(path) else {
            continue;
        };
        let Some((work, season, n)) = coordinates(route) else {
            continue;
        };
        if key != work {
            continue;
        }
        let label = value(&row, &[1, 2])
            .filter(|l| l.len() <= 200)
            .unwrap_or_else(|| format!("{n}. Bölüm"));
        if html::preview(&label) {
            continue;
        }
        let handle = route.replace('/', ".");
        if let Some(prior) = entries.get(&(season, n)) {
            if prior.handle != handle {
                return Err(Failure::InvalidResponse);
            }
            continue;
        }
        entries.insert(
            (season, n),
            direct::Item {
                key: format!("s{season}-e{n}"),
                label,
                season,
                number: n,
                handle,
            },
        );
    }
    Ok(entries.len() - start)
}

fn season_page(id: &str, season: &str, page: usize) -> Result<String, Failure> {
    let mut req = HostHttpRequest::post(
        format!("{}/ajax/more", ORIGINS[0]),
        format!("type=episodes&program_id={id}&page={page}&season={season}"),
    );
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    catalog::request(req)
}

fn index(req: &Request, key: &str) -> Result<Page, Failure> {
    let body = catalog::get(&format!("{}/{key}", ORIGINS[0]))?;
    let mut entries = Index::new();
    let controls = rows(
        &body,
        "html",
        &[
            ("[data-program-id]", "data-program-id"),
            (".load-more[data-season]", "data-season"),
        ],
    )?;
    let mut next = None;
    if let Some(id) = controls
        .first()
        .and_then(|r| value(r, &[0]))
        .filter(|s| direct::slug(s, 64))
    {
        let mut groups = Vec::new();
        for r in rows(
            &body,
            "#video-filter-changer option[value]",
            &[("", "value")],
        )? {
            if let Some(v) = value(&r, &[0]).filter(|s| direct::slug(s, 32))
                && !groups.contains(&v)
            {
                groups.push(v);
            }
        }
        if groups.is_empty() {
            groups.push(
                value(&controls[0], &[1])
                    .filter(|s| direct::slug(s, 32))
                    .unwrap_or_default(),
            );
        }
        let revision = groups
            .join(",")
            .bytes()
            .fold(0xcbf29ce484222325u64, |n, b| {
                (n ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        let scope = format!("{id}-{revision:x}");
        let (mut i, mut page) = match req.cursor.as_deref() {
            None => (0, 0),
            Some(c) => {
                let (owner, offset) = c.split_once('.').ok_or(Failure::Stale)?;
                if owner != scope {
                    return Err(Failure::Stale);
                }
                let (i, p) = offset.split_once('.').ok_or(Failure::Stale)?;
                let i = i
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < groups.len())
                    .ok_or(Failure::Stale)?;
                let p = p
                    .parse::<usize>()
                    .ok()
                    .filter(|p| *p < 12)
                    .ok_or(Failure::Stale)?;
                (i, p)
            }
        };
        // Reserve the last request for lookahead. Do not advertise a
        // continuation for a season whose last response was empty.
        for attempt in 0..3 {
            let Some(season) = groups.get(i) else { break };
            let fragment = season_page(&id, season, page)?;
            let mut selected = Index::new();
            if fragment.trim().is_empty() || append(&mut selected, key, &fragment)? == 0 {
                i += 1;
                page = 0;
            } else if attempt == 2 && !entries.is_empty() {
                break;
            } else {
                if selected.keys().any(|k| entries.contains_key(k)) {
                    return Err(Failure::InvalidResponse);
                }
                entries.append(&mut selected);
                page += 1;
            }
        }
        if i < groups.len() {
            next = Some(format!("{scope}.{i}.{page}"));
        }
    } else if req.cursor.is_some() {
        return Err(Failure::Stale);
    }
    if entries.is_empty() && req.cursor.is_none() {
        append(&mut entries, key, &body)?;
    }
    direct::page(key, entries.into_values().collect(), next, ORIGINS[0])
}

fn stream(info: &Value) -> Result<Value, Failure> {
    let data = &info["video"]["data"];
    if !direct::public(info)
        || !direct::public(&info["video"])
        || !direct::public(data)
        || !direct::public(&data["flavors"])
    {
        return Err(Failure::Unavailable);
    }
    let link = data["flavors"]["hls"]
        .as_str()
        .map(str::trim)
        .filter(|s| {
            s.starts_with("https://") && s.split('?').next().is_some_and(|p| p.ends_with(".m3u8"))
        })
        .ok_or(Failure::Unavailable)?;
    direct::stream(link).ok_or(Failure::Permission)
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "series", |suffix, links| {
        let route = suffix.replace('.', "/");
        coordinates(&route).ok_or(Failure::InvalidResponse)?;
        let body = catalog::get(&format!("{}/{route}", ORIGINS[0]))?;
        let codes = rows(
            &body,
            "[data-video-code]",
            &[
                ("", "data-video-code"),
                ("", "data-drm"),
                ("", "data-premium"),
                ("", "data-requires-login"),
            ],
        )?;
        let [row] = codes.as_slice() else {
            return Err(Failure::Unavailable);
        };
        if row[1..]
            .iter()
            .flatten()
            .any(|s| !matches!(s.trim(), "0" | "false" | ""))
        {
            return Err(Failure::Permission);
        }
        let code = value(row, &[0])
            .filter(|id| direct::slug(id, 128))
            .ok_or(Failure::InvalidResponse)?;
        let response = catalog::get(&format!("{}/player/info?referenceId={code}", ORIGINS[0]))?;
        let info = serde_json::from_str(&response).map_err(|_| Failure::InvalidResponse)?;
        direct::emit(&[stream(&info)?], &[], links)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_numbered_show_episodes() {
        assert_eq!(
            coordinates("fixture/2-sezon-4-bolum"),
            Some(("fixture", 2, 4))
        );
        assert!(coordinates("fixture/2-sezon-4-bolum-fragman").is_none());
        assert!(coordinates("fixture/2-sezon-4-bolum?x").is_none());
        assert!(coordinates("fixture/2-sezon-4-bolum/other").is_none());
    }
    #[test]
    fn hls_requires_public_media() {
        let mut info = serde_json::json!({"video":{"data":{"flavors":{"hls":"https://video.example.test/playlist.m3u8"}}}});
        assert_eq!(
            stream(&info).unwrap()["url"],
            "https://video.example.test/playlist.m3u8"
        );
        info["video"]["data"]["drm"] = true.into();
        assert!(stream(&info).is_err());
    }
}
