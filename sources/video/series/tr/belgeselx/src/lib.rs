// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::Players;
use film_controls::{PASSIVE, coordinate::excluded, services::public_player_origin};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_regional_video::{episode, media, routing};
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

fn root(link: &str) -> Option<&str> {
    let raw = web::route(link).ok()?.strip_prefix("belgesel/")?;
    let name = raw.strip_suffix('/').unwrap_or(raw);
    (!name.is_empty() && name.len() <= 128 && !name.contains('/') && !excluded(name))
        .then_some(name)
}

fn fold(input: &str) -> String {
    input
        .chars()
        .take(256)
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ı' | 'İ' | 'î' | 'Î' => 'i',
            'ş' | 'Ş' => 's',
            'ğ' | 'Ğ' => 'g',
            'ü' | 'Ü' | 'û' | 'Û' => 'u',
            'ö' | 'Ö' => 'o',
            'â' | 'Â' => 'a',
            other if other.is_ascii_alphanumeric() => other.to_ascii_lowercase(),
            _ => ' ',
        })
        .collect()
}

fn lookup(xml: &str, q: &str, page: u32) -> Result<BookPage> {
    let needle = fold(q);
    let words: Vec<_> = needle.split_whitespace().take(32).collect();
    let mut result = web::empty();
    if words.is_empty() || !(1..=1000).contains(&page) {
        return Ok(result);
    }
    let mut skip = (page - 1) * 24;
    let mut slugs = BTreeSet::new();
    for value in xml.split("<loc>").skip(1).take(12_000) {
        let Some((address, _)) = value.split_once("</loc>") else {
            continue;
        };
        let Some(path) = address
            .trim()
            .strip_prefix(Registration::BASE)
            .and_then(|s| s.strip_prefix('/'))
        else {
            continue;
        };
        let Some(slug) = root(path) else { continue };
        let normalized = fold(slug);
        if !words.iter().all(|w| normalized.contains(*w)) || !slugs.insert(slug) {
            continue;
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if result.books.len() == 24 {
            result.has_next_page = true;
            break;
        }
        if let Some(item) = web::item::<Registration>(path, &slug.replace(['-', '_'], " "), None) {
            result.books.push(item);
        }
    }
    Ok(result)
}

fn endpoint(code: &str) -> Option<&'static str> {
    match code {
        "0" => Some("new5"),
        "1" => Some("default"),
        "2" => Some("new1"),
        "3" => Some("new2"),
        "4" => Some("new3"),
        "5" => Some("new4"),
        _ => None,
    }
}

fn public_id(raw: &str) -> bool {
    (1..=14).contains(&raw.len())
        && !raw.starts_with('0')
        && raw.bytes().all(|c| c.is_ascii_digit())
}

// Parse only a single call containing literal quoted fields. Never interpret JavaScript.
fn listing_value(call: &str) -> Option<Episode> {
    if call.len() > 2048 || call.contains(['\\', '\n', '\r']) {
        return None;
    }
    let (name, args) = call
        .trim()
        .trim_end_matches(';')
        .trim()
        .strip_suffix(')')?
        .split_once('(')?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let mut tail = args.trim();
    let mut words = Vec::new();
    loop {
        if words.len() == 16 {
            return None;
        }
        let (word, rest) = tail.strip_prefix('\'')?.split_once('\'')?;
        words.push(word.trim());
        if rest.trim().is_empty() {
            break;
        }
        tail = rest.trim().strip_prefix(',')?.trim();
    }
    if words.len() < 9 || !public_id(words[0]) || excluded(words[4]) || words[4].len() > 512 {
        return None;
    }
    let season = episode::number(words[7])?;
    let ep = episode::number(words[8])?;
    let slots = words[1..4]
        .iter()
        .map(|v| match endpoint(v) {
            Some(_) => *v,
            None => "x",
        })
        .collect::<String>();
    if slots == "xxx" {
        return None;
    }
    let title = if words[4].is_empty() {
        format!("{ep}. Bölüm")
    } else {
        words[4].to_owned()
    };
    Some(Episode {
        target: format!("{}/{season}/{ep}/{slots}", words[0]),
        number: Some(ep),
        title,
        season: Some((season, format!("{season}. Sezon"))),
    })
}

fn selection_key(target: &str) -> Option<(&str, &str)> {
    let mut parts = target.split('/');
    let id = parts.next()?;
    for _ in 0..2 {
        let n = parts.next()?;
        if !public_id(n) || n.len() > 6 {
            return None;
        }
    }
    let slots = parts.next()?;
    if !public_id(id)
        || slots.len() != 3
        || slots == "xxx"
        || parts.next().is_some()
        || !slots
            .bytes()
            .all(|b| b == b'x' || (b'0'..=b'5').contains(&b))
    {
        return None;
    }
    Some((id, slots))
}

// Accept a literal HLS field only, not an executable player, signed PHP hop,
// script expression, credential-bearing URL, playlist wrapper or redirected URL.
fn public_hls(line: &str) -> Option<&str> {
    let rest = line
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let (value, after) = rest.split_once('"')?;
    if !after.trim_start().starts_with([',', '}'])
        || !value.starts_with("https://")
        || !value.ends_with(".m3u8")
        || value.contains(['?', '#', '@', '%', '\\'])
        || excluded(value)
    {
        return None;
    }
    Some(value)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.belgeselx";
    const KEY: &'static str = "belgeselx";
    const BASE: &'static str = "https://belgeselx.com";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "BelgeselX";
    const INFO: &'static str =
        "Belgesel dizileri, arama, sezon ve bölüm bazında oynatıcı seçenekleri.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Son Eklenenler"),
        ("popular", "En Çok İzlenen"),
        ("bilim", "Bilim"),
        ("doga", "Doğa"),
        ("tarih", "Tarih"),
    ];

    fn kind(path: &str) -> Result<&'static str> {
        root(path).map(|_| "series").ok_or(Failure::Permission)
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let route = match section {
            "latest" => "son-eklenenler".to_owned(),
            "popular" => "en-cok-izlenen-belgeseller".to_owned(),
            "bilim" | "doga" | "tarih" => format!("konu/{section}-belgeselleri"),
            _ => return Err(Failure::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}/{route}", Self::BASE))?;
        web::catalog::<Self>(
            &html,
            "a.px-ep-card, a.px-rank-item, a.px-card",
            &[
                ("", "href"),
                (".px-ep-series, .px-rank-title, .px-card-title", ""),
                (".px-ep-thumb, .px-rank-thumb, .px-card-img", "src"),
                (".px-ep-title", ""),
            ],
            false,
        )
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        lookup(
            &web::fetch::<Self>(&format!("{}/sitemap.xml", Self::BASE))?,
            query,
            n,
        )
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let item = web::info::<Self>(
            path,
            html,
            &[
                ("h2.px-info-title", ""),
                (".px-info-desc", ""),
                (".px-info-poster img", "src"),
                ("h1.px-hero-title, h1", ""),
            ],
            Some(".px-stat a[href*='/belgeselkanali/']"),
        )?;
        if excluded(&item.title) {
            return Err(Failure::Permission);
        }
        Ok(item)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        Self::details(path, body)?;
        let mut entries = BTreeMap::new();
        let mut ids = BTreeMap::new();
        let selector = "a.px-ep-row[onclick]:not([data-license]):not([data-drm]):not([data-headers]):not(.locked):not([hidden])";
        let mut rows_here = rows(body, selector, &[("", "onclick")], 512)?;
        if rows_here.is_empty() {
            let cards = rows(body, "a.px-ep-card[href]", &[("", "href")], 128)?;
            let Some(next) = cards
                .first()
                .and_then(|r| field(r, 0))
                .and_then(web::path::<Self>)
                .filter(|next| {
                    next.starts_with(&format!("{}/", path.trim_end_matches('/'))) && *next != path
                })
            else {
                return Err(Failure::Unavailable);
            };
            let html = web::fetch::<Self>(&format!("{}/{next}", Self::BASE))?;
            rows_here = rows(&html, selector, &[("", "onclick")], 512)?;
        }
        for row in rows_here {
            let Some(item) = field(&row, 0).and_then(listing_value) else {
                continue;
            };
            let (id, _) = selection_key(&item.target).ok_or(Failure::InvalidResponse)?;
            let at = (item.season.as_ref().map(|s| s.0), item.number);
            if ids
                .insert(id.to_owned(), at)
                .is_some_and(|existing| existing != at)
            {
                return Err(Failure::Stale);
            }
            let target = item.target.clone();
            if entries
                .insert(at, item)
                .is_some_and(|other| other.target != target)
            {
                return Err(Failure::Stale);
            }
        }
        Ok(entries.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        selection_key(path).is_some()
    }

    const STEPS: Option<web::steps::Handler> =
        Some(|req, edition, target, _| Self::selection(req, edition, target));

    fn needs_steps(target: &str) -> bool {
        selection_key(target).is_some_and(|(_, slots)| {
            let b = slots.as_bytes();
            !slots.contains('x') && b[0] != b[1] && b[0] != b[2] && b[1] != b[2]
        })
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "series" {
            return Err(Failure::Permission);
        }
        let (id, slots) = selection_key(target).ok_or(Failure::Permission)?;
        // Ordinary and saved two-call handles must never acquire the larger budget.
        let limit = if req
            .playback_links()?
            .is_some_and(|s| s.starts_with("builtin.belgeselx.steps.series."))
            && Feature::new("host.playback_steps", 1).supported()
        {
            3
        } else {
            2
        };
        let mut frames = Players::default();
        let mut tracks = Vec::new();
        let mut files = BTreeSet::new();
        let choices = slots
            .char_indices()
            .filter_map(|(index, _)| endpoint(&slots[index..index + 1]).map(|f| (index + 1, f)));
        for (slot, file) in choices.take(limit) {
            let url = format!("{}/video/data/{file}.php?id={id}&sira={slot}", Self::BASE);
            let response = match web::fetch::<Self>(&url) {
                Ok(body) => body,
                Err(Failure::Removed | Failure::Unavailable | Failure::Network) => continue,
                Err(e) => return Err(e),
            };
            if response.len() > 131_072 {
                return Err(Failure::InvalidResponse);
            }
            let lower = response.to_ascii_lowercase();
            if [
                "widevine",
                "drm",
                "licenseurl",
                "licensekey",
                "requestheaders",
                "document.cookie",
                "requireslogin",
                "encrypted",
                "captcha",
                "trailer",
                "premium",
            ]
            .iter()
            .any(|key| lower.contains(key))
            {
                continue;
            }
            for row in rows(
                &response,
                &format!("iframe[src]:not([srcdoc]):not(.ad):not(.trailer){PASSIVE}"),
                &[("", "src"), ("", "title"), ("", "aria-label")],
                16,
            )? {
                if let Some(link) = field(&row, 0) {
                    let hint = field(&row, 1).or_else(|| field(&row, 2)).unwrap_or("");
                    frames.push(link, hint, edition, None);
                }
            }
            for (pos, _) in response.match_indices("file").take(32) {
                if !response[..pos].trim_end().ends_with(['{', ',']) {
                    continue;
                }
                let Some(link) = public_hls(&response[pos + 4..]) else {
                    continue;
                };
                if public_player_origin(link) {
                    continue;
                }
                let Some(track) = media::video(
                    link,
                    None,
                    &format!("Sunucu {slot}"),
                    None,
                    None,
                    None,
                    &format!("{file}-{slot}"),
                ) else {
                    continue;
                };
                if files.insert(link.to_owned()) {
                    tracks.push(track);
                    break;
                }
            }
        }
        tracks.extend(frames.into_tracks());
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_fields_only_and_keep_slot_positions() {
        let item = listing_value("show('42','3','','0','Gün','', '2025','2','6');")
            .expect("literal listing with an empty middle slot");
        assert_eq!(item.target, "42/2/6/3x0");
        assert_eq!(selection_key(&item.target), Some(("42", "3x0")));
        assert!(!Registration::needs_steps(&item.target));
        assert!(!Registration::needs_steps("42/2/6/011"));
        assert!(Registration::needs_steps("42/2/6/012"));
        assert!(listing_value("show('1','0','0','0','title','','','1','2'); run()").is_none());
        assert!(listing_value("show('1',fn(),'0','0','title','','','1','2')").is_none());
        assert!(selection_key("42/2/6/000/extra").is_none());
        assert!(selection_key("42/2/6/xxx").is_none());
    }

    #[test]
    fn no_php_redirects_or_computed_media() {
        assert!(public_hls(":\"https://files.invalid/path.m3u8\"+suffix,").is_none());
        assert!(public_hls(":\"/video/belgeselx.php?cid=10\",").is_none());
    }
}
