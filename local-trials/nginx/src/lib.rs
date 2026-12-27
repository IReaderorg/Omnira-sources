// SPDX-License-Identifier: GPL-3.0-only
// Adapted from Cloudstream's NginxProvider at 7106fbfc. See NOTICE.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, PLAYBACK_INDEX, RESOLVE},
    content::{Page, Request, Track, Work},
    host::{html::Node, http},
    protocol::*,
    templates::media::{self, Edition},
};

mod playback;
use playback::index;
#[cfg(test)]
use playback::{season_number, tracks};
#[cfg(test)]
mod tests;

const CONFIG: &str = include_str!("../source.toml");
const PREFIX: &str = "org.nextreader.local.nginx";
const CATEGORIES: [&str; 2] = ["Movies/", "Series/"];

// Only accept the two literal, single-line JSON-compatible fields in our
// build input. No runtime preference or request can expand the grant.
fn config(text: &str) -> Result<(String, String), Failure> {
    let field = |prefix: &str| {
        let mut fields = text.lines().filter_map(|line| line.strip_prefix(prefix));
        let value = fields.next().ok_or(Failure::Permission)?;
        if fields.next().is_some() {
            return Err(Failure::Permission);
        }
        Ok(value)
    };
    let id: String = serde_json::from_str(field("id = ")?).map_err(|_| Failure::Permission)?;
    let [origin]: [String; 1] =
        serde_json::from_str(field("origins = ")?).map_err(|_| Failure::Permission)?;
    let slug = id
        .strip_prefix(PREFIX)
        .and_then(|s| s.strip_prefix('.'))
        .unwrap_or_default();
    let host = origin.strip_prefix("https://").ok_or(Failure::Permission)?;
    if !(1..=40).contains(&slug.len())
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        || !host.contains('.')
        || host.len() > 253
        || host.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || s.starts_with('-')
                || s.ends_with('-')
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        || !host.as_bytes().last().is_some_and(u8::is_ascii_lowercase)
    {
        return Err(Failure::Permission);
    }
    Ok((id, origin))
}

// Accept a single autoindex child. Preserve the encoded href for stable keys.
// Only encoded spaces and valid non-ASCII UTF-8 match the host's work keys.
fn decode(segment: &str) -> Option<String> {
    if segment.is_empty() || segment.len() > 220 || segment.starts_with('.') {
        return None;
    }
    let mut input = segment.bytes();
    let mut out = Vec::with_capacity(segment.len());
    while let Some(b) = input.next() {
        if b == b'%' {
            let hi = char::from(input.next()?).to_digit(16)?;
            let lo = char::from(input.next()?).to_digit(16)?;
            let byte = (hi * 16 + lo) as u8;
            if byte.is_ascii() && byte != b' ' {
                return None;
            }
            out.push(byte);
        } else if b.is_ascii_alphanumeric() || b"-_.()~".contains(&b) {
            out.push(b);
        } else {
            return None;
        }
    }
    let name = String::from_utf8(out).ok()?;
    (!name.trim().is_empty() && !name.chars().any(char::is_control)).then_some(name)
}

fn item(key: &str) -> Result<(&'static str, String), Failure> {
    for category in CATEGORIES {
        if let Some(name) = key
            .strip_prefix(category)
            .and_then(|s| s.strip_suffix('/'))
            .and_then(decode)
        {
            return Ok((category, name));
        }
    }
    Err(Failure::Permission)
}

fn document(path: &str) -> Result<Node, Failure> {
    let (_, origin) = config(CONFIG)?;
    let mut req = HostHttpRequest::get(format!("{origin}/{path}"));
    req.use_cookies = false;
    req.allow_redirects = false;
    let response = http::request(&req).map_err(|_| Failure::Network)?;
    if response.final_url != req.url {
        return Err(Failure::Permission);
    }
    match response.status {
        200 if response.body.len() <= 512 * 1024 => {
            Node::parse(&response.body).map_err(|_| Failure::InvalidResponse)
        }
        200 => Err(Failure::InvalidResponse),
        401 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        _ => Err(Failure::Unavailable),
    }
}

fn children(path: &str) -> Result<Vec<String>, Failure> {
    let doc = document(path)?;
    let links = doc
        .select("a[href]")
        .map_err(|_| Failure::InvalidResponse)?;
    if links.len() > 4096 {
        return Err(Failure::InvalidResponse);
    }
    let mut names: Vec<_> = links
        .into_iter()
        .filter_map(|a| a.attr("href"))
        .filter(|s| decode(s.strip_suffix('/').unwrap_or(s)).is_some())
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

fn folder(
    key: &str,
    list: &mut impl FnMut(&str) -> Result<Vec<String>, Failure>,
) -> Result<Vec<String>, Failure> {
    let (category, _) = item(key)?;
    if !list(category)?.iter().any(|s| s == &key[category.len()..]) {
        return Err(Failure::Removed);
    }
    list(key)
}

fn nfo<'a>(names: &'a [String], category: &str) -> Result<&'a str, Failure> {
    if category == "Series/" {
        return names
            .iter()
            .any(|s| s == "tvshow.nfo")
            .then_some("tvshow.nfo")
            .ok_or(Failure::Removed);
    }
    let mut files = names
        .iter()
        .filter(|s| s.ends_with(".nfo") && *s != "tvshow.nfo");
    let file = files.next().ok_or(Failure::Removed)?;
    if files.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    Ok(file)
}

fn browse(
    listing: Option<&str>,
    query: &str,
    page: u32,
    filters: &[FilterValue],
) -> Result<BookPage, Failure> {
    if page == 0 || !filters.is_empty() || query.len() > 256 {
        return Err(Failure::Unsupported);
    }
    let (_, origin) = config(CONFIG)?;
    let needle = query.trim().to_lowercase();
    let mut books = Vec::new();
    for (id, category) in ["popular", "series"].into_iter().zip(CATEGORIES) {
        if listing.is_some_and(|wanted| wanted != id) {
            continue;
        }
        for name in children(category)? {
            let key = format!("{category}{name}");
            let Ok((_, title)) = item(&key) else { continue };
            if title.to_lowercase().contains(&needle) {
                books.push(BookItem {
                    key: format!("{origin}/{key}"),
                    title,
                    author: None,
                    cover_url: None,
                });
            }
        }
    }
    let mut rows = books
        .into_iter()
        .skip(((page - 1) as usize).saturating_mul(40));
    Ok(BookPage {
        books: rows.by_ref().take(40).collect(),
        has_next_page: rows.next().is_some(),
    })
}

fn details(url: &str) -> Result<BookDetails, Failure> {
    let (_, origin) = config(CONFIG)?;
    let key = url
        .strip_prefix(&format!("{origin}/"))
        .ok_or(Failure::Permission)?;
    let (category, fallback) = item(key)?;
    let entries = folder(key, &mut children)?;
    let file = nfo(&entries, category)?;
    let doc = document(&format!("{key}{file}"))?;
    let text = |selector: &str| -> Result<Option<String>, Failure> {
        Ok(doc
            .select_first(selector)
            .map_err(|_| Failure::InvalidResponse)?
            .map(|n| n.text().trim().to_owned())
            .filter(|s| !s.is_empty()))
    };
    Ok(BookDetails {
        key: url.into(),
        title: text("title")?.unwrap_or(fallback),
        description: text("plot")?,
        genres: doc
            .select("genre")
            .map_err(|_| Failure::InvalidResponse)?
            .into_iter()
            .take(32)
            .map(|n| n.text())
            .collect(),
        cover_url: entries
            .iter()
            .any(|s| s == "poster.jpg")
            .then(|| format!("{url}poster.jpg")),
        author: None,
        status: None,
    })
}

#[derive(Default)]
struct Nginx;
nextreader_source_sdk::export_extended_source!(Nginx);

impl Source for Nginx {
    fn manifest(&self) -> SourceManifest {
        let (id, base_urls) = match config(CONFIG) {
            Ok((id, origin)) => (id, vec![origin]),
            Err(_) => (PREFIX.into(), Vec::new()),
        };
        SourceManifest {
            id,
            name: "Nginx operator library".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls,
            supports_latest: false,
            description: "Film and series folders on a single operator-authorized HTTPS origin."
                .into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        [("popular", "Movies"), ("series", "Series")]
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
        if !matches!(listing, "popular" | "series") {
            return Err("source.unsupported".into());
        }
        browse(Some(listing), "", page, filters).map_err(|e| e.code().into())
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        browse(None, query, page, filters).map_err(|e| e.code().into())
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        details(key).map_err(|e| e.code().into())
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err("source.unsupported".into())
    }
}

impl ExtendedSource for Nginx {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
        ]
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        config(CONFIG)?;
        if req.cursor.is_some() || req.part_key.is_some() || req.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let (category, title) = item(&req.work_key)?;
        let kind = if category == "Movies/" {
            "movie"
        } else {
            "series"
        };
        Ok(Work::playback_catalog(&req.work_key, kind, title).into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let (_, origin) = config(CONFIG)?;
        let mut page = index(req, children)?;
        for part in &mut page.work.parts {
            for segment in &mut part.segments {
                for track in &mut segment.tracks {
                    let path = track.url.take().ok_or(Failure::InvalidResponse)?;
                    track.url = Some(format!("{origin}/{path}"));
                }
            }
        }
        Ok(page)
    }
}
