// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, api};
use omnira_regional_video::{Guest, episode::number,
    web::{self, Episode, Hosted, Result, Web}};
use omnira_source_sdk::{capabilities::Failure, content::{Page, Request},
    protocol::{BookDetails, BookPage}, templates::media::Edition};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const CATEGORIES: &str = "wp-json/wp/v2/categories?per_page=100&_fields=id,count,link,name,slug";
const POSTS: &str = "wp-json/wp/v2/posts";
const FIELDS: &str = "id,link,title,categories,yoast_head_json.og_image";

struct PublicPage;
impl Provider for PublicPage {
    const ID: &'static str = Registration::ID;
    const KEY: &'static str = Registration::KEY;
    const BASE: &'static str = Registration::BASE;
    const NAME: &'static str = Registration::NAME;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const PATHS: &'static [&'static str] = &[CATEGORIES, POSTS];
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("", "series")];
    const SEARCH: (&'static str, &'static str) = (POSTS, "search");
}

fn data(path: &str, limit: usize) -> Result<Vec<Value>> {
    let text = web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))?;
    match api::parse(&text)? {
        Value::Array(items) if items.len() <= limit => Ok(items),
        _ => Err(Failure::InvalidResponse),
    }
}

fn slug(path: &str) -> Option<&str> {
    let simple = path.trim_end_matches('/');
    let term = ["category/", "kategori/", "dizi/", "diziler/"].iter()
        .find_map(|v| simple.strip_prefix(*v)).unwrap_or(simple);
    api::slug(term).filter(|v| !matches!(*v, "uncategorized" | "wp-json" | "wp-admin" | "hesap" |
        "giris" | "cikis" | "kayit" | "wp-login" | "login" | "profil" | "logout" | "delete"))
}

fn point(path: &str) -> Option<(&str, u32, u32)> {
    let base = slug(path)?.strip_suffix("-izle").unwrap_or(slug(path)?);
    let (prefix, ep) = base.strip_suffix("-bolum")?.rsplit_once('-')?;
    let (root, season) = if let Some(v) = prefix.strip_suffix("-sezon") {
        let (title, s) = v.rsplit_once('-')?;
        (title, number(s)?)
    } else { (prefix, 1) };
    Some((api::slug(root)?, season, number(ep)?))
}

fn fold(raw: &str) -> String {
    raw.replace(['I', 'İ', 'ı'], "i").replace('-', " ").to_lowercase()
}

fn name(raw: &str) -> Option<String> {
    let text = api::name(raw)?.replace("&#8217;", "'").replace("&#8211;", "–").replace("&amp;", "&");
    (!text.contains(['<', '>'])).then_some(text)
}

fn catalog(rows: &[Value], term: Option<&str>, categories: bool) -> BookPage {
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    let needle = term.map(fold);
    for row in rows.iter().filter(|x| api::public(x)) {
        let Some(path) = row["link"].as_str().and_then(web::path::<Registration>) else { continue };
        let title = if categories {
            if row["count"].as_u64().unwrap_or_default() == 0
                || row["slug"].as_str() != slug(path)
            {
                continue;
            }
            row["name"].as_str()
        } else {
            if point(path).is_none() { continue; }
            row["title"]["rendered"].as_str()
        };
        let Some(label) = title.and_then(name) else { continue };
        if needle.as_ref().is_some_and(|q| !fold(&label).contains(q) && !fold(path).contains(q)) {
            continue;
        }
        let poster = row["yoast_head_json"]["og_image"][0]["url"].as_str();
        if let Some(item) = web::item::<Registration>(path, &label, poster)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    page
}

fn catalog_id(series: &str, rows: &[Value]) -> Result<Option<u64>> {
    let mut id = None;
    for row in rows.iter().filter(|v| api::public(v)) {
        if row["slug"].as_str() != Some(series) { continue; }
        let Some(path) = row["link"].as_str().and_then(web::path::<Registration>) else { continue };
        if slug(path) != Some(series) { continue; }
        let next = row["id"].as_u64().filter(|n| *n > 0).ok_or(Failure::InvalidResponse)?;
        if id.replace(next).is_some_and(|v| v != next) { return Err(Failure::Stale); }
    }
    Ok(id)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.yerlidiziler";
    const KEY: &'static str = "yerlidiziler";
    const BASE: &'static str = "https://yerlidiziler.com.tr";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "YerliDiziler";
    const INFO: &'static str = "Yerli dizilerin kategori arşivi ve bölüm oynatıcıları.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "Yerli Diziler"), ("episodes", "Son Bölümler"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        match section {
            "series" if n == 1 => Ok(catalog(&data(CATEGORIES, 100)?, None, true)),
            "series" => Ok(web::empty()),
            "episodes" => {
                let rows = data(&format!("{POSTS}?per_page=30&_fields={FIELDS}&page={n}"), 30)?;
                let mut page = catalog(&rows, None, false);
                page.has_next_page = rows.len() == 30 && !page.books.is_empty();
                Ok(page)
            }
            _ => Err(Failure::Unsupported),
        }
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n > 1 { return Ok(web::empty()); }
        let hits = catalog(&data(CATEGORIES, 100)?, Some(term), true);
        if !hits.books.is_empty() { return Ok(hits); }
        let query = omnira_source_sdk::simple::encode_query_component(term);
        let path = format!("{POSTS}?search={query}&per_page=20&_fields={FIELDS}");
        Ok(catalog(&data(&path, 20)?, None, false))
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "series").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, body, &[
            ("h1", ""), ("meta[name=description]", "content"), ("meta[property='og:image']", "content"),
            ("meta[property='og:title']", "content"), ("img.poster", "src"),
        ], None)?;
        api::name(&info.title).ok_or(Failure::Permission)?;
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let record = Self::details(path, body)?;
        let selected = point(path);
        let key = slug(path).ok_or(Failure::Permission)?;
        let title = selected.map_or(key, |v| v.0);
        let Some(id) = catalog_id(title, &data(CATEGORIES, 100)?)? else {
            let (_, season, n) = selected.ok_or(Failure::Removed)?;
            return Ok(vec![Episode {
                target: path.into(), title: record.title, number: Some(n),
                season: Some((season, format!("{season}. Sezon"))),
            }]);
        };
        let url = format!("{POSTS}?categories={id}&per_page=100&_fields=id,link,title,yoast_head_json.og_image");
        let mut items = BTreeMap::new();
        for row in data(&url, 100)?.into_iter().filter(api::public) {
            let Some(href) = row["link"].as_str().and_then(web::path::<Self>) else { continue };
            let Some((owner, season, n)) = point(href) else { continue };
            if title != owner { continue; }
            let Some(label) = row["title"]["rendered"].as_str().and_then(name) else { continue };
            let item = Episode {
                target: href.into(), title: label, number: Some(n),
                season: Some((season, format!("{season}. Sezon"))),
            };
            if items.insert((season, n), item).is_some_and(|first| first.target != href) {
                return Err(Failure::Stale);
            }
        }
        if let Some((_, season, n)) = selected
            && items.get(&(season, n)).is_none_or(|row| row.target != path)
        {
            return Err(Failure::Stale);
        }
        Ok(items.into_values().collect())
    }

    fn playable(path: &str) -> bool { point(path).is_some() }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        if !Self::playable(path) || edition.work_kind != "series" { return Err(Failure::Permission); }
        Channel::<PublicPage>::selection(req, edition, &format!("ep/{path}"))
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
