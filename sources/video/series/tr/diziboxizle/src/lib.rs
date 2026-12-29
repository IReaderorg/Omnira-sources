// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;
fn cards(url: &str, page: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let next = format!(".paginate-links a.next, a[href*='/page/{}/']", page.saturating_add(1));
    let more = !rows(&html, &next, &[("", "href")], 32)?.is_empty();
    let mut items = web::catalog::<Channel<Registration>>(&html, "div.single-item", &[
        (".categorytitle a, .cat-img a", "href"), (".categorytitle a", ""),
        (".cat-img img", "data-src"), (".cat-img a", "title"), (".cat-img img", "src"),
    ], more)?;
    items.books.retain(|v| bigbull_public::api::name(&v.title).is_some());
    Ok(items)
}

fn archive(page: u32) -> String {
    let root = format!("{}/dizi-arsivi/", Registration::BASE);
    if page == 1 { root } else { format!("{root}page/{page}/") }
}

// Only fold a public episode post with both coordinates into its
// canonical series. A year or another trailing number is never a season.
fn root(raw: &str) -> Option<&str> {
    let path = web::path::<Channel<Registration>>(raw)?.trim_end_matches('/');
    let (prefix, tail) = path.rsplit_once("-sezon-")?;
    let (slug, season) = prefix.rsplit_once('-')?;
    let (episode, end) = tail.split_once("-bolum")?;
    if !matches!(end, "" | "-izle") || slug.contains("-sezon-")
        || [season, episode].iter().any(|v| v.starts_with('0') || v.parse::<u16>().is_err()) {
        return None;
    }
    bigbull_public::api::slug(slug)
}

fn add_posts(out: &mut BookPage, json: &str) -> Result<()> {
    use bigbull_public::api;
    let value = api::parse(json)?;
    let posts = value.as_array().filter(|items| items.len() <= 20).ok_or(Failure::InvalidResponse)?;
    for row in posts.iter().filter(|v| api::public(v)) {
        let Some(slug) = row["url"].as_str().and_then(root) else { continue };
        let Some(raw) = row["title"].as_str().and_then(api::name) else { continue };
        let title = raw.split_once(". Sezon").and_then(|(v, _)| v.rsplit_once(' '))
            .map(|(name, _)| name).filter(|s| !s.is_empty()).unwrap_or(raw);
        if let Some(item) = web::item::<Channel<Registration>>(&format!("{slug}/"), title, None)
            && !out.books.iter().any(|v| v.key == item.key)
        {
            out.books.push(item);
        }
    }
    Ok(())
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.diziboxizle";
    const KEY: &'static str = "diziboxizle";
    const BASE: &'static str = "https://diziboxizle.com";
    const NAME: &'static str = "DiziboxIzle";
    const INFO: &'static str = "Dizi arşivi, bölüm kayıtlarından arama ve oynatıcı seçimi.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "latest", "Son Eklenenler", "filtrele=tarih&sirala=DESC";
        "rated", "IMDb 7+", "filtrele=imdb&sirala=DESC&imdb=7";
        "aksiyon", "Aksiyon", "tur=aksiyon";
        "drama", "Dram", "tur=drama";
        "komedi", "Komedi", "tur=komedi";
        "korku", "Korku", "tur=korku";
        "romantik", "Romantik", "tur=romantik";
        "bilimkurgu", "Bilim Kurgu", "tur=bilimkurgu";
        "gerilim", "Gerilim", "tur=gerilim";
        "gizem", "Gizem", "tur=gizem";
        "macera", "Macera", "tur=macera";
        "suc", "Suç", "tur=suc";
    );

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        cards(&format!("{}?{}", archive(page), Self::PATHS[n]), page)
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        let mut results = match cards(&web::query(&archive(n), "kelime", term)?, n) {
            Ok(page) => page,
            Err(Failure::Removed | Failure::Unavailable) => web::empty(),
            Err(error) => return Err(error),
        };
        let endpoint = format!("{}/wp-json/wp/v2/search", Self::BASE);
        let url = format!("{}&per_page=20&page={n}", web::query(&endpoint, "search", term)?);
        match web::fetch::<Channel<Self>>(&url) {
            Ok(posts) => add_posts(&mut results, &posts)?,
            Err(Failure::Removed | Failure::Network | Failure::Unavailable) if !results.books.is_empty() => {},
            Err(error) => return Err(error),
        }
        Ok(results)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
