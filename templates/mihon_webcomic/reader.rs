//! ABI 1 bridge for single-author public archives. Provider modules own selectors,
//! edition boundaries and permitted chapter paths. No mirror or offline rights
//! are inferred from a public page.
use crate::SITE;
pub use mihon_illustrated::*;
pub use omnira_source_sdk::host::html::Node;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, PREFERENCES, RESOLVE},
    content::{Page, Request, Segment, Work},
    host::settings,
    preferences::{Field, Schema, VERSION},
    templates::media::{self, Edition},
};
use std::collections::BTreeSet;

pub struct Entry {
    pub path: String,
    pub item: ChapterItem,
}

pub struct Archive {
    pub entries: Vec<Entry>,
    pub more: bool,
}

pub trait Strip {
    const NOTES: bool = false;
    const DIRECT: bool = false;

    fn validate_work(key: &str) -> ResultOf<()>;
    fn books() -> ResultOf<Vec<BookDetails>>;
    fn entries(work: &str, page: u32) -> ResultOf<Archive>;
    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>>;

    fn segments(path: &str, asset: Option<&str>) -> ResultOf<Vec<Segment>> {
        if asset.is_some() {
            return Err(DENIED.into());
        }
        let (mut pictures, mut prose) = (0, 0);
        media::pages(pages(path)?.into_iter().map(|value| {
            let id = if matches!(value, ChapterPageContent::ImageUrl { .. }) {
                pictures += 1;
                format!("page-{pictures}")
            } else {
                prose += 1;
                format!("text-{prose}")
            };
            (id, value)
        }))
    }

    fn direct_path(_key: &str) -> ResultOf<String> {
        Err(DENIED.into())
    }
}

#[derive(Default)]
pub struct Webcomic;

pub fn book(key: &str, title: &str, author: &str, cover: Option<&str>) -> ResultOf<BookDetails> {
    Ok(BookDetails {
        key: key.into(),
        title: title.into(),
        author: Some(author.into()),
        cover_url: cover.map(|path| SITE.image(path)).transpose()?,
        description: Some(SITE.description.into()),
        genres: vec![],
        status: None,
    })
}

pub fn year(key: &str) -> ResultOf<u32> {
    key.strip_prefix("archive/")
        .and_then(|raw| raw.parse::<u32>().ok().filter(|n| raw == n.to_string()))
        .filter(|n| (1900..=2199).contains(n))
        .ok_or_else(|| DENIED.into())
}

pub fn document(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&SITE.image(&format!("/{path}"))?)?)
}

pub fn href(doc: &str, node: &Node) -> ResultOf<String> {
    links::path(&SITE, doc, &node.attr("href").ok_or(INVALID)?)
}

pub fn label(raw: &str) -> ResultOf<String> {
    let title = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.len() > 512 || title.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    Ok(title)
}

pub fn chapter(work: &str, path: String, title: &str, date: Option<i64>) -> ResultOf<Entry> {
    let route = path.trim_end_matches('/');
    if route
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err(DENIED.into());
    }
    safe_path(&path)?;
    // Relative keys are projected by the illustrated host. Escape punctuation
    // rather than binding an episode to its position in a mutable directory.
    let key = if Webcomic::DIRECT {
        SITE.image(&format!("/{path}"))?
    } else {
        let mut id = String::new();
        for byte in route.bytes() {
            if byte.is_ascii_alphanumeric() || b"/-._".contains(&byte) {
                id.push(char::from(byte));
            } else {
                id.push_str(&format!("~{byte:02x}"));
            }
        }
        chapter_key(work, &id)
    };
    if key.len() > 256 {
        return Err(LIMIT.into());
    }
    Ok(Entry {
        path,
        item: ChapterItem {
            key,
            title: label(title)?,
            number: None,
            date_upload: date,
        },
    })
}

pub fn image(doc: &str, img: &Node) -> ResultOf<ChapterPageContent> {
    let url = links::absolute(&SITE, doc, &img.attr("src").ok_or(INVALID)?)?;
    let alt = img
        .attr("alt")
        .filter(|value| !value.trim().is_empty() && value.len() <= 1024);
    Ok(ChapterPageContent::ImageUrl { url, alt })
}

pub fn text(out: &mut Vec<ChapterPageContent>, value: &str) -> ResultOf<()> {
    let text = value.trim();
    if text.len() > 16_384 {
        return Err(LIMIT.into());
    }
    if !text.is_empty() {
        out.push(ChapterPageContent::Text { text: text.into() });
    }
    Ok(())
}

pub fn notes() -> bool {
    Webcomic::NOTES && settings::get("showAuthorsNotes").as_deref() == Some("true")
}

fn index(key: &str, n: u32) -> ResultOf<Archive> {
    if !(1..=100).contains(&n) {
        return Err(LIMIT.into());
    }
    Webcomic::validate_work(key)?;
    let result = Webcomic::entries(key, n)?;
    let rows = &result.entries;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(INVALID.into());
    }
    let mut keys = BTreeSet::new();
    if rows.iter().any(|entry| !keys.insert(&entry.item.key)) {
        return Err(INVALID.into());
    }
    Ok(result)
}

fn selected(key: &str, chapter: &str) -> ResultOf<Entry> {
    if chapter.split_once("/chapter/").map(|p| p.0) != Some(key) {
        return Err(DENIED.into());
    }
    index(key, 1)?
        .entries
        .into_iter()
        .find(|e| e.item.key == chapter)
        .ok_or_else(|| DENIED.into())
}

fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
    let result = Webcomic::pages(path)?;
    if result.len() > 512 {
        return Err(LIMIT.into());
    }
    if !result
        .iter()
        .any(|v| matches!(v, ChapterPageContent::ImageUrl { .. }))
    {
        return Err(INVALID.into());
    }
    Ok(result)
}

impl Source for Webcomic {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.id.into(),
            name: SITE.name.into(),
            lang: SITE.lang.into(),
            version: 1,
            nsfw: SITE.nsfw,
            base_urls: SITE.origins.iter().map(|v| (*v).into()).collect(),
            supports_latest: false,
            description: SITE.description.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing::popular()]
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if listing != "popular" {
            return Err(UNSUPPORTED.into());
        }
        self.search("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        if page == 0 || query.len() > 256 || !filters.is_empty() {
            return Err(INVALID.into());
        }
        let mut books = vec![];
        if page == 1 {
            let q = query.trim().to_lowercase();
            for item in Self::books()? {
                if [
                    Some(&item.title),
                    item.author.as_ref(),
                    item.description.as_ref(),
                ]
                .into_iter()
                .flatten()
                .any(|v| v.to_lowercase().contains(&q))
                {
                    books.push(BookItem {
                        key: item.key,
                        title: item.title,
                        author: item.author,
                        cover_url: item.cover_url,
                    });
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        Self::books()?
            .into_iter()
            .find(|b| b.key == key)
            .ok_or_else(|| DENIED.into())
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        let n = page.unwrap_or(1);
        if !(1..=100).contains(&n) {
            return Err(LIMIT.into());
        }
        let archive = index(key, if Self::DIRECT { n } else { 1 })?;
        let start = if Self::DIRECT {
            0
        } else {
            n.checked_sub(1).ok_or(INVALID)? as usize * 100
        };
        if Self::DIRECT && archive.entries.len() > 100 {
            return Err(LIMIT.into());
        }
        let has_next_page = archive.more || archive.entries.len().saturating_sub(start) > 100;
        Ok(ChapterPage {
            chapters: archive
                .entries
                .into_iter()
                .skip(start)
                .take(100)
                .map(|e| e.item)
                .collect(),
            has_next_page,
        })
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        if Self::DIRECT {
            return pages(&Self::direct_path(key)?);
        }
        let (work, _) = key.split_once("/chapter/").ok_or(DENIED)?;
        pages(&selected(work, key)?.path)
    }
}

fn failure(message: String) -> Failure {
    match message.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        UNSUPPORTED => Failure::Unsupported,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        LIMIT | "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    }
}

impl ExtendedSource for Webcomic {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = vec![];
        if !Self::DIRECT {
            caps.extend([
                CONTENT.optional(),
                RESOLVE.optional(),
                ILLUSTRATED.optional(),
            ]);
        }
        if Self::NOTES {
            caps.push(PREFERENCES.optional());
        }
        caps
    }

    fn preferences(&self) -> Result<Schema, Failure> {
        if !Self::NOTES {
            return Err(Failure::Unsupported);
        }
        Ok(Schema {
            version: VERSION,
            items: vec![Field {
                key: "showAuthorsNotes".into(),
                label: "Show author's notes".into(),
                kind: "switch".into(),
                defaults: vec!["false".into()],
                ..Field::default()
            }],
        })
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if Self::DIRECT
            || request.part_key.is_some()
            || request.cursor.is_some()
            || request.asset_key.is_some()
        {
            return Err(Failure::Unsupported);
        }
        Self::validate_work(&request.work_key).map_err(failure)?;
        let mut work = Work::illustrated_catalog(&request.work_key, SITE.kind, SITE.name);
        work.language = Some(SITE.lang.into());
        Ok(work.into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        if Self::DIRECT
            || (request.asset_key.is_some() && request.part_key.is_none())
            || (request.cursor.is_some() && request.part_key.is_some())
        {
            return Err(Failure::Unsupported);
        }
        let key = &request.work_key;
        Self::validate_work(key).map_err(failure)?;
        let edition = Edition {
            direction: Some(SITE.direction),
            language: Some(SITE.lang),
            ..Edition::manga()
        };
        let mut work = edition.work(key, SITE.name, vec![]);
        let mut next_cursor = None;
        if let Some(part) = &request.part_key {
            let row = selected(key, part).map_err(failure)?;
            let segments =
                Self::segments(&row.path, request.asset_key.as_deref()).map_err(failure)?;
            work.parts
                .push(edition.part(part, &row.item.title, segments));
        } else {
            let offset = match request.cursor.as_deref() {
                None => 0,
                Some("256") => 256,
                Some("512") => 512,
                Some("768") => 768,
                _ => return Err(Failure::Permission),
            };
            let archive = index(key, 1).map_err(failure)?;
            if offset >= archive.entries.len() {
                return Err(Failure::Removed);
            }
            if archive.entries.len() > offset + 256 {
                next_cursor = Some((offset + 256).to_string());
            }
            for entry in archive.entries.into_iter().skip(offset).take(256) {
                work.parts
                    .push(edition.part(&entry.item.key, &entry.item.title, vec![]));
            }
        }
        Ok(Page { work, next_cursor })
    }
}
