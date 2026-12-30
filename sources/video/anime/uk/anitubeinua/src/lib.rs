// SPDX-License-Identifier: GPL-3.0-only
//! The catalog can contact AniTube only. Publishing an episode emits a
//! dependency reference and never contacts an embedded player or CDN.
mod player;

use europe_video::{Fail, Result, get, text};
use omnira_regional_video::web::{self, field, rows};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DEPENDENCIES, HTML_ROWS, METADATA, PLAYBACK_INDEX, RESOLVE, UTILITIES,
    },
    content::{Page, Request, Work},
    dependencies::Requirement,
    host::http,
    protocol::*,
    simple::encode_query_component,
};

const SITE: &str = "https://anitube.in.ua";
const EXTRACTOR: &str = "org.omnira.uk.csst";
const NAME: &str = "AniTube UA";

#[derive(Default)]
struct Catalog;
omnira_source_sdk::export_extended_source!(Catalog);

fn article(path: &str) -> Result<&str> {
    let part = web::route(path)?
        .strip_prefix("anime/")
        .and_then(|v| v.strip_suffix(".html"))
        .ok_or(Fail::Permission)?;
    let (id, slug) = part.split_once('-').ok_or(Fail::Permission)?;
    if !(1..=12).contains(&id.len())
        || !id.bytes().all(|b| b.is_ascii_digit())
        || slug.is_empty()
        || slug.contains('/')
        || restricted(slug)
    {
        return Err(Fail::Permission);
    }
    Ok(id)
}

fn restricted(value: &str) -> bool {
    let value = value.to_lowercase();
    ["18+", "r-18", "хентай", "hentai", "nsfw"]
        .iter()
        .any(|x| value.contains(x))
}

fn image(raw: &str) -> Option<String> {
    let path = raw.strip_prefix(SITE).unwrap_or(raw).strip_prefix('/')?;
    if path.starts_with('/') || path.contains(['?', '#', ':', '\\']) || path.contains("..") {
        return None;
    }
    europe_video::https(&format!("{SITE}/{path}")).map(str::to_owned)
}

fn titles(body: &str, next: Option<u32>) -> Result<BookPage> {
    let mut page = web::empty();
    for row in rows(
        body,
        ".story",
        &[
            (".story_c h2 a", "href"),
            (".story_c h2 a", ""),
            (".story_c_l span.story_post img", "src"),
            ("a img", "data-src"),
            ("div.text_content a", "href"),
            ("div.text_content a", ""),
        ],
        256,
    )? {
        let idx = if field(&row, 0).is_some() { 0 } else { 4 };
        let Some(href) = field(&row, idx) else {
            continue;
        };
        let Some(path) = href.strip_prefix(SITE).unwrap_or(href).strip_prefix('/') else {
            continue;
        };
        if article(path).is_err() {
            continue;
        }
        let Some(title) = field(&row, idx + 1)
            .and_then(|raw| text(raw, 512))
            .filter(|v| !restricted(v))
        else {
            continue;
        };
        let key = format!("{SITE}/{path}");
        if !page.books.iter().any(|b| b.key == key) {
            page.books.push(BookItem {
                key,
                title: title.into(),
                author: None,
                cover_url: field(&row, 2).or_else(|| field(&row, 3)).and_then(image),
            });
        }
    }
    if let Some(n) = next {
        let selector = format!("a[href$='/anime/page/{n}'], a[href$='/anime/page/{n}/']");
        page.has_next_page = !page.books.is_empty()
            && rows(body, &selector, &[("", "href")], 64)?
                .iter()
                .filter_map(|r| field(r, 0))
                .any(|href| {
                    href.strip_prefix(SITE)
                        .unwrap_or(href)
                        .trim_end_matches('/')
                        == format!("/anime/page/{n}")
                });
    }
    Ok(page)
}

fn detail(body: &str, key: &str) -> Result<BookDetails> {
    for row in rows(body, "link[rel~=canonical]", &[("", "href")], 4)? {
        let href = field(&row, 0).ok_or(Fail::Stale)?;
        if href != key && Some(href) != key.strip_prefix(SITE) {
            return Err(Fail::Stale);
        }
    }
    let values = rows(
        body,
        "html",
        &[
            (".story_c h2", ""),
            (".story_c_left span.story_post img", "src"),
            ("div.my-text", ""),
            (".story_c_r", ""),
        ],
        1,
    )?;
    let fields = values.first().ok_or(Fail::InvalidResponse)?;
    let title = field(fields, 0)
        .and_then(|s| text(s, 512))
        .ok_or(Fail::InvalidResponse)?;
    if restricted(title) || field(fields, 3).is_some_and(restricted) {
        return Err(Fail::Permission);
    }
    let mut genres = Vec::new();
    for tag in rows(body, ".story_c_r a[href*='/anime/']", &[("", "")], 48)? {
        if let Some(name) = field(&tag, 0).and_then(|v| text(v, 64))
            && !genres.iter().any(|g| g == name)
        {
            genres.push(name.to_owned());
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title: title.into(),
        cover_url: field(fields, 1).and_then(image),
        description: field(fields, 2)
            .and_then(|s| text(s, 8192))
            .map(str::to_owned),
        author: None,
        status: None,
        genres,
    })
}

impl Source for Catalog {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.uk.anitubeinua".into(),
            name: NAME.into(),
            lang: "uk".into(),
            version: 5,
            nsfw: false,
            base_urls: vec![SITE.into()],
            supports_latest: true,
            description: "Аніме з відкритими списками епізодів. Потрібен окремий модуль CSST."
                .into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "latest".into(),
            label: "Нові".into(),
        }]
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        if id != "latest" || !(1..=1000).contains(&page) || !filters.is_empty() {
            return Err(Fail::Unsupported.into());
        }
        let html = get(&format!("{SITE}/anime/page/{page}"))?;
        titles(&html, (page < 1000).then_some(page + 1)).map_err(String::from)
    }

    fn search(
        &self,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        if !filters.is_empty() || page == 0 {
            return Err(Fail::Unsupported.into());
        }
        if page > 1 {
            return Ok(web::empty());
        }
        let query = text(query, 256)
            .filter(|s| !restricted(s))
            .ok_or(Fail::Permission)?;
        let encoded = encode_query_component(query).replace("%20", "+");
        let body = search_form(
            &format!("{SITE}/"),
            format!("do=search&subaction=search&story={encoded}"),
        )?;
        titles(&body, None).map_err(String::from)
    }

    fn get_book_details(&self, key: &str) -> std::result::Result<BookDetails, String> {
        let path = key
            .strip_prefix(SITE)
            .and_then(|v| v.strip_prefix('/'))
            .ok_or(Fail::Permission)?;
        article(path)?;
        detail(&get(key)?, key).map_err(String::from)
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> std::result::Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }
    fn get_chapter_content(&self, _: &str) -> std::result::Result<Vec<ChapterPageContent>, String> {
        Err(Fail::Unsupported.into())
    }
}

impl ExtendedSource for Catalog {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            METADATA.required(),
            DEPENDENCIES.required(),
            UTILITIES.required(),
            HTML_ROWS.required(),
        ]
    }

    fn dependencies(&self) -> Result<Vec<Requirement>> {
        Ok(vec![Requirement {
            id: EXTRACTOR.into(),
            min_version: 1,
            max_version: Some(4),
            sha256: None,
        }])
    }

    fn content(&self, request: &Request) -> Result<Page> {
        if request.asset_key.is_some() || request.part_key.is_some() || request.cursor.is_some() {
            return Err(Fail::Unsupported);
        }
        article(&request.work_key)?;
        Ok(Work::playback_catalog(&request.work_key, "anime", NAME).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        if request.asset_key.is_some() || request.part_key.is_some() {
            return Err(Fail::Unsupported);
        }
        let id = article(&request.work_key)?;
        let url = format!("{SITE}/{}", request.work_key);
        let html = get(&url)?;
        detail(&html, &url)?;
        player::index(request, id, &html)
    }
}

fn search_form(url: &str, fields: String) -> Result<String> {
    let mut request = HostHttpRequest::post(url, fields);
    request.allow_redirects = false;
    request.use_cookies = false;
    request.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let response = http::request(&request).map_err(|e| match e.as_str() {
        "source.permission" => Fail::Permission,
        "source.rate_limited" => Fail::RateLimited,
        "source.verification" => Fail::Verification,
        "source.authentication" => Fail::Authentication,
        _ => Fail::Network,
    })?;
    if response.final_url != url {
        return Err(Fail::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || response
            .body
            .contains("challenges.cloudflare.com/turnstile")
        || response.body.contains("<title>Just a moment...</title>")
    {
        return Err(Fail::Verification);
    }
    match response.status {
        200 if (1..=2_097_152).contains(&response.body.len()) => Ok(response.body),
        200 => Err(Fail::InvalidResponse),
        401 => Err(Fail::Authentication),
        402 => Err(Fail::Subscription),
        300..=399 | 403 => Err(Fail::Permission),
        404 | 410 => Err(Fail::Removed),
        429 => Err(Fail::RateLimited),
        451 => Err(Fail::Region),
        _ => Err(Fail::Unavailable),
    }
}
