// SPDX-License-Identifier: GPL-3.0-or-later
//! Offline-only Rust adaptation of Phisher98's AllMovieLandProvider v16.
//! https://github.com/Phisher98/cloudstream-extensions-phisher/tree/1e020195431c03b2f2a22e7d51429c20797a8c37/AllMovieLandProvider
//! The catalog selectors and season/episode structure follow the Kotlin source.
//! Synthetic inputs replace the entire player integration. No provider host,
//! account, player script, or retrieval of third-party media is supported.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, PLAYBACK_INDEX, RESOLVE},
    content::{Page, Request, Work},
    host::{html::Node, http},
    protocol::*,
};

mod playback;
#[cfg(test)]
mod tests;

const BASE: &str = "https://allmovieland.example.test";

fn kind(key: &str) -> Result<&'static str, Failure> {
    let (section, file) = key.split_once('/').ok_or(Failure::Permission)?;
    let slug = file.strip_suffix(".html").ok_or(Failure::Permission)?;
    if slug.is_empty()
        || slug.len() > 180
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(Failure::Permission);
    }
    match section {
        "films" => Ok("movie"),
        "series" => Ok("series"),
        _ => Err(Failure::Permission),
    }
}

fn relative(url: &str) -> Result<&str, String> {
    url.strip_prefix(BASE)
        .unwrap_or(url)
        .strip_prefix('/')
        .filter(|path| {
            !path.is_empty()
                && path.len() <= 512
                && path.split('/').all(|s| !matches!(s, "" | "." | ".."))
                && path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_'))
        })
        .ok_or_else(|| "source.permission".into())
}

fn fetch(path: &str) -> Result<String, Failure> {
    let mut request = HostHttpRequest::get(format!("{BASE}/{path}"));
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = http::request(&request).map_err(|_| Failure::Unavailable)?;
    if response.final_url != request.url {
        return Err(Failure::Permission);
    }
    if response.status != 200 {
        return Err(Failure::Unavailable);
    }
    if response.body.len() > 512 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    Ok(response.body)
}

fn document(path: &str) -> Result<Node, String> {
    Node::parse(&fetch(path).map_err(Failure::code)?)
}

fn image(node: &Node, selector: &str, attr: &str) -> Result<Option<String>, String> {
    node.select_first(selector)?
        .and_then(|img| img.attr(attr))
        .map(|url| relative(&url).map(|path| format!("{BASE}/{path}")))
        .transpose()
}

fn label(node: &Node, selector: &str) -> Result<String, String> {
    node.select_first(selector)?
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "source.invalid_response".into())
}

#[derive(Default)]
struct AllMovieLand;
nextreader_source_sdk::export_extended_source!(AllMovieLand);

impl Source for AllMovieLand {
    fn manifest(&self) -> SourceManifest {
        SourceManifest{
            id:"org.nextreader.local.allmovieland".into(),
            name:"AllMovieLandProvider (offline trial)".into(), lang:"en".into(),
            version:16,nsfw:false,base_urls:vec![BASE.into()],supports_latest:false,
            description:"Offline synthetic replay of Phisher98's AllMovieLandProvider v16. No live provider access.".into(),
        }
    }
    fn listings(&self) -> Vec<Listing> {
        [("popular", "Films"), ("series", "Series")]
            .into_iter()
            .map(|(id, label)| Listing {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }
    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if page != 1 || !filters.is_empty() {
            return Err("source.unsupported".into());
        }
        let path = match listing {
            "popular" => "films/",
            "series" => "series/",
            _ => return Err("source.unsupported".into()),
        };
        let doc = document(path)?;
        let mut books = Vec::new();
        for row in doc.select("article.short-mid")? {
            let href = row
                .select_first("a[href]")?
                .and_then(|link| link.attr("href"))
                .ok_or("source.invalid_response")?;
            let key = relative(&href)?;
            let category = label(&row, "span.new-short__cats")?.to_lowercase();
            if !key.starts_with(path) || !category.contains(path.trim_end_matches('/')) {
                return Err("source.invalid_response".into());
            }
            kind(key).map_err(Failure::code)?;
            books.push(BookItem {
                key: format!("{BASE}/{key}"),
                title: label(&row, "a > h3")?,
                author: None,
                cover_url: image(
                    &row,
                    "div.new-short__poster > a.new-short__poster--link > img",
                    "data-src",
                )?,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let key = relative(book_key)?;
        kind(key).map_err(Failure::code)?;
        let doc = document(key)?;
        Ok(BookDetails {
            key: format!("{BASE}/{key}"),
            title: label(&doc, "h1.fs__title")?,
            author: None,
            status: None,
            cover_url: image(&doc, "img.fs__poster-img", "src")?,
            description: doc
                .select_first("div.fs__descr--text > p")?
                .map(|p| p.text()),
            genres: doc
                .select("div.xfs__item--value[itemprop=genre] > a")?
                .into_iter()
                .map(|g| g.text())
                .collect(),
        })
    }
    fn search(&self, _: &str, _: u32, _: &[FilterValue]) -> Result<BookPage, String> {
        Err("source.unsupported".into())
    }
    fn get_chapters(&self, _: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: Vec::new(),
            has_next_page: false,
        })
    }
    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err("source.unsupported".into())
    }
}

impl ExtendedSource for AllMovieLand {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
        ]
    }
    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let key = &request.work_key;
        Ok(Work::playback_catalog(key, kind(key)?, playback::title(key)).into())
    }
    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        let key = &request.work_key;
        kind(key)?;
        if request.cursor.is_some() || request.asset_key.is_some() != request.part_key.is_some() {
            return Err(Failure::Unsupported);
        }
        // Synthetic, already-authorized descriptors supplied by the replay.
        let data = fetch(&format!("fixtures/{key}.json"))?;
        playback::selection(request, &data)
    }
}
