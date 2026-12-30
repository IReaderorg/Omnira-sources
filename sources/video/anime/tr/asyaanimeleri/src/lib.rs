// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{coordinate::excluded, frames::local_page};
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

#[path = "../../../../../../templates/bigbull_public/src/anime_mirror.rs"]
mod anime_mirror;
use std::collections::BTreeMap;

fn slug(path: &str) -> Option<&str> {
    let item = web::route(path)
        .ok()?
        .strip_prefix("series/")?
        .trim_end_matches('/');
    (!item.is_empty() && item.len() <= 116 && !item.contains('/') && !excluded(item))
        .then_some(item)
}

fn root(target: &str) -> Option<String> {
    let (shape, rest) = web::route(target).ok()?.split_once('/')?;
    let (id, _) = rest.split_once('/')?;
    let suffix = match shape {
        "p" => "",
        "d" => "/",
        _ => return None,
    };
    let path = format!("series/{id}{suffix}");
    slug(&path)?;
    Some(path)
}

fn next_search(path: &str, href: &str) -> bool {
    let Some((_, page)) = path.rsplit_once("&paged=") else {
        return false;
    };
    let Some(next) = page.parse::<u32>().ok().and_then(|n| n.checked_add(1)) else {
        return false;
    };
    let Some((root, query)) = href.split_once('?') else {
        return false;
    };
    if !matches!(
        root.strip_prefix(Registration::BASE).unwrap_or(root),
        "" | "/"
    ) {
        return false;
    }
    query
        .split('&')
        .find_map(|p| p.strip_prefix("paged="))
        .and_then(|s| s.parse::<u32>().ok())
        == Some(next)
}

fn catalog(path: &str, search: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))?;
    let more = search
        && rows(&html, ".pagination a.next[href]", &[("", "href")], 4)?
            .iter()
            .filter_map(|row| field(row, 0))
            .any(|href| next_search(path, href));
    let mut out = web::catalog::<Registration>(
        &html,
        "article.bs",
        &[
            ("a[itemprop=url]", "href"),
            ("a[itemprop=url]", "title"),
            ("img", "data-src"),
            ("a[itemprop=url]", ""),
            ("img", "src"),
        ],
        more,
    )?;
    out.books.retain(|v| !excluded(&v.title));
    Ok(out)
}

fn index(path: &str, html: &str) -> Result<Vec<(Episode, String)>> {
    let show = slug(path).ok_or(Failure::Permission)?;
    Registration::details(path, html)?;
    let is_film = rows(html, ".spe span", &[("", "")], 64)?
        .iter()
        .filter_map(|r| field(r, 0)?.split_once(':'))
        .any(|(k, v)| k.trim() == "Tip" && v.trim() == "Movie");
    let list = rows(
        html,
        ".eplister li a[href]",
        &[("", "href"), (".epl-num", ""), (".epl-title", "")],
        512,
    )?;
    if is_film && list.len() > 1 {
        return Err(Failure::Stale);
    }
    let shape = if path.ends_with('/') { "d" } else { "p" };
    let mut found = BTreeMap::<Option<u32>, (Episode, String)>::new();
    let mut seen = std::collections::BTreeSet::new();
    for row in list {
        let Some(url) = field(&row, 0).and_then(|p| local_page::<Registration>(p, "")) else {
            continue;
        };
        if url == path && !is_film || url.starts_with("series/") && url != path {
            continue;
        }
        let number = if is_film {
            None
        } else {
            let Some(n) = field(&row, 1)
                .and_then(|s| {
                    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
                    let suffix = s[end..].trim_start_matches([' ', '.']);
                    if suffix.is_empty() || suffix.to_lowercase().starts_with("bölüm") {
                        s[..end].parse::<u32>().ok()
                    } else {
                        None
                    }
                })
                .filter(|n| (1..=999999).contains(n))
            else {
                continue;
            };
            Some(n)
        };
        let title = field(&row, 2)
            .map(str::to_owned)
            .unwrap_or_else(|| number.map_or_else(|| "Film".to_owned(), |n| format!("Bölüm {n}")));
        if excluded(&title) || title.len() > 512 {
            continue;
        }
        let tag = number.map_or_else(|| "film".to_owned(), |n| format!("e{n}"));
        let handle = if let Some(tail) = url.strip_prefix(show).and_then(|s| s.strip_prefix('-')) {
            format!("{shape}/{show}/{tag}/rel/{tail}")
        } else {
            format!("{shape}/{show}/{tag}/abs/{url}")
        };
        if web::route(&handle).is_err() {
            continue;
        }
        let item = Episode {
            target: handle,
            title,
            number,
            season: None,
        };
        if found
            .get(&number)
            .is_some_and(|(old, _)| old.target == item.target && old.title == item.title)
        {
            continue;
        }
        if !seen.insert(url.to_owned()) || found.insert(number, (item, url.to_owned())).is_some() {
            return Err(Failure::Stale);
        }
    }
    Ok(found.into_values().collect())
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.asyaanimeleri";
    const KEY: &'static str = "asyaanimeleri";
    const BASE: &'static str = "https://asyaanimeleri.top";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "AsyaAnimeleri";
    const INFO: &'static str = "Anime ve filmler için türler, bölümler ve kaynak seçenekleri.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const NSFW: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Son Eklenenler"),
        ("aksiyon", "Aksiyon"),
        ("spor", "Spor"),
        ("dovus-sanatlari", "Dövüş Sanatları"),
        ("komedi", "Komedi"),
        ("ecchi", "Ecchi"),
        ("harem", "Harem"),
        ("okul", "Okul"),
        ("shounen", "Shounen"),
        ("comic", "Comic"),
        ("fantastik", "Fantastik"),
        ("macera", "Macera"),
        ("reenkarnasyon", "Reenkarnasyon"),
        ("tarihsel", "Tarihsel"),
        ("romantizm", "Romantizm"),
        ("bilim-kurgu", "Bilim-Kurgu"),
        ("buyu", "Büyü"),
        ("dogaustu", "Doğaüstü"),
        ("isekai", "Isekai"),
        ("tarihi", "Tarihi"),
        ("askeri", "Askeri"),
        ("dedektif", "Dedektif"),
        ("dram", "Dram"),
        ("gerilim", "Gerilim"),
        ("gizem", "Gizem"),
        ("hayat-dilimi", "Hayat Dilimi"),
        ("hayatta-kalma", "Hayatta Kalma"),
        ("josei", "Josei"),
        ("kanli", "Kanlı"),
        ("korku", "Korku"),
        ("mecha", "Mecha"),
        ("mitoloji", "Mitoloji"),
        ("muzik", "Müzik"),
        ("oyun", "Oyun"),
        ("parodi", "Parodi"),
        ("psikolojik", "Psikolojik"),
        ("romantik", "Romantik"),
        ("saglik", "Sağlık"),
        ("samuray", "Samuray"),
        ("seinen", "Seinen"),
        ("seytanlar", "Şeytanlar"),
        ("shoujo", "Shoujo"),
        ("strateji-oyunu", "Strateji Oyunu"),
        ("super-guc", "Süper Güç"),
        ("ters-harem", "Ters Harem"),
        ("uzay", "Uzay"),
        ("vahset", "Vahşet"),
        ("vampir", "Vampir"),
        ("yaris", "Yarış"),
        ("zaman-yolculugu", "Zaman Yolculuğu"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        if section == "latest" {
            return catalog("series/", false);
        }
        if !Self::LISTS.iter().any(|p| p.0 == section) {
            return Err(Failure::Unsupported);
        }
        catalog(&format!("genres/{section}/"), false)
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if excluded(term) {
            return Ok(web::empty());
        }
        let value = omnira_source_sdk::simple::encode_query_component(term);
        catalog(&format!("?s={value}&paged={n}"), true)
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "anime").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut item = web::info::<Self>(
            path,
            body,
            &[
                ("meta[property='og:title']", "content"),
                (".synp .entry-content", ""),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
            ],
            Some(".genxed a"),
        )?;
        if let Some(clean) = item.title.strip_suffix(" - Asya Animeleri") {
            item.title = clean.trim().to_owned();
        }
        if item.title.is_empty() || excluded(&item.title) || item.genres.iter().any(|g| excluded(g))
        {
            return Err(Failure::Permission);
        }
        Ok(item)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        Ok(index(path, body)?
            .into_iter()
            .map(|(item, _)| item)
            .collect())
    }

    fn playable(target: &str) -> bool {
        root(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let path = root(target).ok_or(Failure::Permission)?;
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let (chosen, episode) = index(&path, &body)?
            .into_iter()
            .find(|(e, _)| e.target == target)
            .ok_or(Failure::Stale)?;
        let page = if episode == path {
            body
        } else {
            web::fetch::<Self>(&format!("{}/{episode}", Self::BASE))?
        };
        omnira_regional_video::episode::merge(
            (None, chosen.number),
            omnira_regional_video::players::page_scope(&page)?,
        )
        .ok_or(Failure::Stale)?;
        let services = anime_mirror::choices(&page, "#pembed")?;
        routing::selected(req, edition, Self::NAME, services.into_tracks())
    }
}

#[path = "../../../../../../templates/regional_genres/reader.rs"]
mod genres;

type Catalog = Guest<Hosted<Registration>, 5>;
omnira_source_sdk::export_extended_source!(genres::Grouped<Catalog, 1>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_next_search_page() {
        let page = "?s=Su&paged=2";
        assert!(next_search(page, "/?s=Su&paged=3"));
        assert!(!next_search(page, "/?s=Su&paged=2"));
        assert!(!next_search(
            page,
            "https://outside.example.test/?s=Su&paged=3"
        ));
    }
}
