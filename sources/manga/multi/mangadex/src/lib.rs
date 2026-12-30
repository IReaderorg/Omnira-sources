//! Private ABI 1 trial. Public catalog data only, with no account or session.
//! The title key includes the translation so refreshes keep the linked edition.
use omnira_source_sdk::{Source, host, protocol::*, simple::encode_query_component};
use serde_json::Value;

mod catalog;
mod chapters;
mod illustrated;
#[cfg(test)]
mod tests;

const SITE: &str = "https://mangadex.org";
const API: &str = "https://api.mangadex.org";
const UPLOADS: &str = "https://uploads.mangadex.org";
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const LANGUAGES: &[&str] = &[
    "en", "es", "es-la", "fr", "pt-br", "de", "it", "ar", "fa", "id", "ru", "ja", "ko", "zh",
    "zh-hk", "pt", "vi", "th", "tr", "uk", "pl", "nl", "ms", "tl", "hi", "bn", "ta", "te", "ur",
    "he", "el", "bg", "cs", "hu", "ro", "sr", "sk", "hr", "fi", "sv", "da", "no", "ca", "af", "sq",
    "az", "eu", "be", "my", "cv", "eo", "et", "ka", "ga", "jv", "kk", "la", "lt", "mn", "ne", "uz",
];
const STATUS: &[&str] = &["all", "ongoing", "completed", "hiatus", "cancelled"];

// "all" selects an index, never a chapter language returned by the API.
const ALL: &str = "all";

fn edition_code(value: &str) -> bool {
    value == ALL || LANGUAGES.contains(&value)
}
// Original language is a discovery constraint, never the saved translation.
const ORIGINALS: &[(&str, &[&str])] = &[
    ("all", &[]),
    ("Japanese (manga)", &["ja"]),
    ("Korean (manhwa)", &["ko"]),
    ("Chinese (manhua)", &["zh", "zh-hk"]),
];
const RESULT_WINDOW: u32 = 10_000;
const INCLUDES: &str = "includes%5B%5D=author&includes%5B%5D=cover_art";

#[derive(Default)]
struct MangaDex;

omnira_source_sdk::export_extended_source!(MangaDex);

fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
            }
        })
}

fn book_parts(key: &str) -> Result<(&str, &str), String> {
    let work = key.strip_prefix("https://mangadex.org/").ok_or(DENIED)?;
    work_parts(work)
}

fn work_parts(work: &str) -> Result<(&str, &str), String> {
    let rest = work.strip_prefix("title/").ok_or(DENIED)?;
    rest.split_once('/')
        .or_else(|| rest.split_once("?lang="))
        .filter(|(id, lang)| uuid(id) && edition_code(lang))
        .ok_or_else(|| DENIED.into())
}

// Classify only the public site's challenge. Never follow or retain Location.
fn verification_page(location: &str) -> bool {
    let Some(path) = location
        .strip_prefix(SITE)
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return false;
    };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    !path.contains(['\\', '\r', '\n', '\t'])
        && !path.split('/').any(|part| matches!(part, "." | ".."))
        && path.split('/').any(|part| part == "challenge")
}

fn request(path: &str) -> Result<Value, String> {
    let mut req = HostHttpRequest::get(format!("{API}{path}"));
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = host::http::request(&req)?;
    if response.final_url != req.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 => {}
        301 | 302 | 303 | 307 | 308
            if response
                .headers
                .get("location")
                .is_some_and(|value| verification_page(value)) =>
        {
            return Err("source.verification".into());
        }
        401 | 403 => return Err(DENIED.into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let value: Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
    if value["result"] != "ok" {
        return Err(INVALID.into());
    }
    Ok(value)
}

fn offset(page: u32, limit: u32) -> Result<u32, String> {
    page.checked_sub(1)
        .and_then(|p| p.checked_mul(limit))
        .filter(|n| *n < RESULT_WINDOW)
        .ok_or_else(|| "source.limit".into())
}

fn collection(value: &Value, start: u32, limit: u32) -> Result<(&[Value], bool), String> {
    let rows = value["data"].as_array().ok_or(INVALID)?;
    let total = value["total"].as_u64().ok_or(INVALID)?;
    let end = u64::from(start) + rows.len() as u64;
    if value["offset"] != start
        || value["limit"] != limit
        || rows.len() > limit as usize
        || (end < total && rows.len() != limit as usize)
        || (!rows.is_empty() && end > total)
    {
        return Err(INVALID.into());
    }
    Ok((rows, end < total))
}

fn filename(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('.')
        && !value.contains("..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl Source for MangaDex {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.local.mangadex".into(),
            name: "MangaDex".into(),
            lang: "multi".into(),
            version: 5,
            nsfw: false,
            base_urls: vec![SITE.into(), API.into(), UPLOADS.into()],
            supports_latest: true,
            description: concat!(
                "Local MangaDex trial for safe-rated titles. ",
                "Chapter credits are shown with the chapter title."
            )
            .into(),
        }
    }

    fn filters(&self) -> Vec<FilterDef> {
        [
            ("language", "Translation language", LANGUAGES),
            ("status", "Publication status", STATUS),
        ]
        .into_iter()
        .map(|(id, label, values)| FilterDef::Select {
            id: id.into(),
            label: label.into(),
            options: values
                .iter()
                .copied()
                .chain((id == "language").then_some(ALL))
                .map(str::to_owned)
                .collect(),
        })
        .chain([
            FilterDef::Select {
                id: "original".into(),
                label: "Original language".into(),
                options: ORIGINALS.iter().map(|(name, _)| (*name).into()).collect(),
            },
            FilterDef::Text {
                id: "group".into(),
                label: "Find titles by scanlation group UUID".into(),
            },
            FilterDef::Toggle {
                id: "available".into(),
                label: "Only titles with available chapters".into(),
                default: false,
            },
            catalog::FORMAT.definition(),
            catalog::AUDIENCE.definition(),
        ])
        .collect()
    }

    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        let order = match listing_id {
            "popular" => "followedCount",
            "latest" => "latestUploadedChapter",
            _ => return Err("source.unsupported".into()),
        };
        catalog::list(page, filters, &format!("order%5B{order}%5D=desc"))
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if query.trim().is_empty() || query.len() > 512 {
            return Err("source.limit".into());
        }
        catalog::search(query.trim(), page, filters)
    }

    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let (id, lang) = book_parts(book_key)?;
        let response = request(&format!("/manga/{id}?{INCLUDES}"))?;
        if response["data"]["id"] != id {
            return Err(INVALID.into());
        }
        let mut book = catalog::details(&response["data"], lang)?;
        // A saved ABI 1 link may still identify the edition with ?lang=.
        book.key = book_key.to_owned();
        Ok(book)
    }

    fn get_chapters(&self, book_key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let (id, lang) = book_parts(book_key)?;
        chapters::feed(id, lang, page.unwrap_or(1), 100, false).map(|(feed, _)| feed)
    }

    fn get_chapter_content(&self, chapter_key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let id = chapter_key
            .strip_prefix("https://mangadex.org/chapter/")
            .filter(|id| uuid(id))
            .ok_or(DENIED)?;
        // A saved legacy chapter key has no title or edition attached. Recheck
        // availability and the current parent before requesting any page route.
        let row = chapters::lookup(id)?;
        let (book, lang) = chapters::parent(&row)?;
        if chapters::chapter(&row, book, lang)?.is_none() {
            return Err("source.unavailable".into());
        }
        let response = chapters::at_home(id)?;
        if response["chapter"]["data"]
            .as_array()
            .map(Vec::len)
            .map(|n| n as u64)
            != row["attributes"]["pages"].as_u64()
        {
            return Err("source.stale".into());
        }
        chapters::images(&response)
    }
}
