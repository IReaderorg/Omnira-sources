// SPDX-License-Identifier: GPL-3.0-or-later
//! Wikimedia Commons public File namespace, with a separate language category
//! per installation. Never follow a page redirect or retain a media URL.
use crate::{CATEGORY, DESCRIPTION, ID, LABEL, LANG, NAME};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, PLAYBACK_INDEX, RESOLVE},
    content::{Page, Request, Track, Work},
    host::http,
    protocol::*,
    simple::encode_query_component,
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::BTreeSet;

const SITE: &str = "https://commons.wikimedia.org";
const UPLOAD: &str = "https://upload.wikimedia.org/wikipedia/commons/";
const API: &str =
    "https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2";
// Commons MediaInfo entity IDs share the file page ID and survive renames.
// The video host requires a relative key without a namespace colon.
const PREFIX: &str = "entity/M";
const LIMIT: u32 = 12;

#[derive(Default)]
pub struct Commons;

fn number(text: &str) -> Result<u64, Failure> {
    text.parse::<u64>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == text)
        .ok_or(Failure::InvalidResponse)
}

fn work(key: &str) -> Result<u64, Failure> {
    number(key.strip_prefix(PREFIX).ok_or(Failure::InvalidResponse)?)
}

fn book(key: &str) -> Result<u64, Failure> {
    work(
        key.strip_prefix(SITE)
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(Failure::Permission)?,
    )
}

fn key(id: u64) -> String {
    format!("{SITE}/{PREFIX}{id}")
}

fn fetch(url: String) -> Result<Value, Failure> {
    let mut req = HostHttpRequest::get(&url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert(
        "Api-User-Agent".into(),
        "OmniraCommons/1.0 (https://github.com/IReaderorg/Omnira-sources)".into(),
    );
    let r = http::request(&req).map_err(|err| match err.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    })?;
    if r.final_url != url || matches!(r.status, 300..=399 | 401 | 403) {
        return Err(Failure::Permission);
    }
    if r.status == 429 {
        return Err(Failure::RateLimited);
    }
    if r.status != 200 {
        return Err(Failure::Unavailable);
    }
    if r.body.len() > 2 * 1024 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let result: Value = serde_json::from_str(&r.body).map_err(|_| Failure::InvalidResponse)?;
    if result.get("error").is_some() {
        return Err(Failure::Unavailable);
    }
    Ok(result)
}

// The public API appends campaign parameters to files and thumbnails.
// Only discard this specific metadata; never downgrade a signed URL.
fn asset_path<'a>(raw: &'a str, prefix: &str) -> Option<&'a str> {
    let raw = if let Some((base, args)) = raw.split_once('?') {
        if args.len() > 512
            || !args.split('&').all(|pair| {
                pair.split_once('=').is_some_and(|(key, value)| {
                    matches!(key, "utm_source" | "utm_campaign" | "utm_content")
                        && !value.is_empty()
                        && !value.contains(['?', '#', '\\'])
                        && !value.contains(char::is_control)
                })
            })
        {
            return None;
        }
        base
    } else {
        raw
    };
    let path = raw.strip_prefix(prefix)?;
    let lower = path.to_ascii_lowercase();
    if path.is_empty()
        || path.len() > 2048
        || path.contains(['?', '#', '\\', ':'])
        || path.contains(char::is_control)
        || path.contains(char::is_whitespace)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        || ["%2e", "%2f", "%5c", "%00"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return None;
    }
    Some(raw)
}

fn upload(raw: &str) -> Option<&str> {
    asset_path(raw, UPLOAD)
}

fn thumbnail(raw: &str) -> Option<&str> {
    asset_path(raw, "https://thumb.wikimedia.org/wikipedia/commons/thumb/")
        .or_else(|| asset_path(raw, "https://upload.wikimedia.org/wikipedia/commons/thumb/"))
}

fn file(row: &Value) -> Option<(&Value, BookItem)> {
    if row["ns"] != 6
        || ["missing", "invalid", "redirect"]
            .iter()
            .any(|k| row.get(k).is_some())
    {
        return None;
    }
    let id = row["pageid"].as_u64().filter(|i| *i > 0)?;
    let title = row["title"]
        .as_str()?
        .strip_prefix("File:")?
        .rsplit_once('.')?
        .0
        .trim();
    if title.is_empty() || title.contains(char::is_control) {
        return None;
    }
    let info = row["videoinfo"].as_array()?.first()?;
    // Wikimedia reports many Ogg videos as application/ogg. Accept only
    // videos, and offer only the WebM transcodes bound to this original.
    let mime = info["mime"].as_str()?;
    if info.get("filehidden").is_some()
        || info.get("suppressed").is_some()
        || info.get("badfile").is_some()
        || !(mime.starts_with("video/")
            || (mime == "application/ogg" && info["mediatype"] == "VIDEO"))
    {
        return None;
    }
    let cover_url = info["thumburl"]
        .as_str()
        .and_then(thumbnail)
        .map(str::to_owned);
    Some((
        info,
        BookItem {
            key: key(id),
            title: title.to_owned(),
            author: None,
            cover_url,
        },
    ))
}

fn query(term: &str, page: u32) -> Result<String, Failure> {
    if !(1..=500).contains(&page) || term.len() > 180 || term.contains(char::is_control) {
        return Err(Failure::InvalidResponse);
    }
    // Category and media type are fixed. User input is a literal title phrase.
    let phrase = term
        .split(|ch: char| !ch.is_alphanumeric() && !matches!(ch, '\u{0900}'..='\u{097f}'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if !term.is_empty() && phrase.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    let mut search = format!(
        "incategory:\"{}\" filetype:video",
        CATEGORY.replace(' ', "_")
    );
    if !phrase.is_empty() {
        search.push_str(&format!(" intitle:\"{phrase}\""))
    }
    Ok(format!(
        "{API}&generator=search&gsrnamespace=6&gsrlimit={LIMIT}&gsroffset={}&gsrsearch={}&prop=videoinfo&viprop=url%7Cmime%7Cmediatype&viurlwidth=320",
        (page - 1) * LIMIT,
        encode_query_component(&search)
    ))
}

fn listing(term: &str, page: u32) -> Result<BookPage, Failure> {
    let reply = fetch(query(term, page)?)?;
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(rows) = reply["query"]["pages"].as_array() {
        if rows.len() > LIMIT as usize {
            return Err(Failure::InvalidResponse);
        }
        for row in rows {
            if let Some((_, item)) = file(row)
                && seen.insert(item.key.clone())
            {
                books.push((row["index"].as_u64().unwrap_or(u64::MAX), item));
            }
        }
        books.sort_by_key(|(index, _)| *index);
    } else if reply.get("batchcomplete").is_none() {
        return Err(Failure::InvalidResponse);
    }
    Ok(BookPage {
        books: books.into_iter().map(|(_, item)| item).collect(),
        has_next_page: page < 500
            && reply["continue"]["gsroffset"].as_u64() == Some(u64::from(page * LIMIT)),
    })
}

fn metadata(id: u64) -> Result<Value, Failure> {
    let category = encode_query_component(&format!("Category:{CATEGORY}"));
    let mut doc = fetch(format!(
        "{API}&pageids={id}&prop=categories%7Cvideoinfo&clcategories={category}&viprop=url%7Cmime%7Cmediatype%7Csize%7Cderivatives%7Cextmetadata&viextmetadatafilter=LicenseShortName&viurlwidth=320"
    ))?;
    let pages = doc["query"]["pages"]
        .as_array_mut()
        .filter(|p| p.len() == 1)
        .ok_or(Failure::Removed)?;
    Ok(pages.remove(0))
}

fn check(row: &Value, id: u64) -> Result<(&Value, BookItem, &str), Failure> {
    if row["pageid"].as_u64() != Some(id) {
        return Err(Failure::Stale);
    }
    let category = format!("Category:{CATEGORY}");
    if !row["categories"]
        .as_array()
        .is_some_and(|cats| cats.iter().any(|c| c["ns"] == 14 && c["title"] == category))
    {
        return Err(Failure::Permission);
    }
    let (info, item) = file(row).ok_or(Failure::Unavailable)?;
    let license = info["extmetadata"]["LicenseShortName"]["value"]
        .as_str()
        .ok_or(Failure::Permission)?;
    match license {
        "Public domain" | "CC0" | "CC0 1.0" => (),
        _ => {
            let (kind, ver) = license.rsplit_once(' ').ok_or(Failure::Permission)?;
            if !matches!(kind, "CC BY" | "CC BY-SA")
                || !matches!(ver, "1.0" | "2.0" | "2.5" | "3.0" | "4.0")
            {
                return Err(Failure::Permission);
            }
        }
    }
    Ok((info, item, license))
}

fn dimension(info: &Value, key: &str) -> Option<u32> {
    info[key]
        .as_u64()
        .filter(|v| (1..=16384).contains(v))
        .map(|v| v as u32)
}

fn tracks(info: &Value) -> Result<Vec<Track>, Failure> {
    let original = info["url"]
        .as_str()
        .and_then(upload)
        .ok_or(Failure::Permission)?;
    let path = original.strip_prefix(UPLOAD).ok_or(Failure::Permission)?;
    let mut pieces = path.split('/');
    let (Some(a), Some(b), Some(name), None) =
        (pieces.next(), pieces.next(), pieces.next(), pieces.next())
    else {
        return Err(Failure::InvalidResponse);
    };
    if a.len() != 1
        || b.len() != 2
        || !b.starts_with(a)
        || !b.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(Failure::InvalidResponse);
    }
    let mut rows = Vec::new();
    if info["mime"] == "video/webm" && name.to_ascii_lowercase().ends_with(".webm") {
        rows.push((
            "original".to_owned(),
            original,
            dimension(info, "height"),
            dimension(info, "width"),
        ));
    }
    // Only the transcoder's WebM renditions beneath this exact original.
    let prefix = format!("{UPLOAD}transcoded/{path}/{name}.");
    let mut sizes = BTreeSet::new();
    for r in info["derivatives"]
        .as_array()
        .into_iter()
        .flatten()
        .take(48)
    {
        let Some(url) = r["src"].as_str().and_then(upload) else {
            continue;
        };
        let Some(suffix) = url.strip_prefix(&prefix) else {
            continue;
        };
        let Some(h) = dimension(r, "height") else {
            continue;
        };
        if !suffix.ends_with(".webm")
            || suffix.contains('/')
            || !r["type"]
                .as_str()
                .is_some_and(|t| t.split(';').next() == Some("video/webm"))
            || !sizes.insert(h)
        {
            continue;
        }
        rows.push((format!("webm-{h}"), url, Some(h), dimension(r, "width")));
    }
    if rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(rows
        .into_iter()
        .take(16)
        .map(|(key, url, height, width)| {
            let label = if key == "original" {
                "Original".to_owned()
            } else {
                format!("{}p", height.unwrap_or_default())
            };
            let mut track = Track::file(&key, "video", &label, url.to_owned());
            track.seekable = true;
            if let (Some(w), Some(h)) = (width, height) {
                track.width = Some(w);
                track.height = Some(h);
            }
            track.language = Some(LANG.into());
            track.format = Some("webm".into());
            track
        })
        .collect())
}

impl Source for Commons {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(),
            name: NAME.into(),
            lang: LANG.into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into(), "https://upload.wikimedia.org".into()],
            supports_latest: false,
            description: DESCRIPTION.into(),
        }
    }
    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: LABEL.into(),
        }]
    }
    fn get_book_list(
        &self,
        section: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if section != "popular" || !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        Ok(listing("", page)?)
    }
    fn search(&self, term: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() || term.trim().is_empty() {
            return Err(Failure::InvalidResponse.into());
        }
        Ok(listing(term.trim(), page)?)
    }
    fn get_book_details(&self, url: &str) -> Result<BookDetails, String> {
        let id = book(url)?;
        let row = metadata(id)?;
        let (_, item, license) = check(&row, id)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            description: Some(format!(
                "{license}\nWikimedia Commons · {SITE}/wiki/Special:Redirect/page/{id}"
            )),
            genres: vec![CATEGORY.into()],
            status: None,
        })
    }
    fn get_chapters(&self, url: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        book(url)?;
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }
    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

// The online catalog must keep the exact offline work identity. The
// publisher's current title belongs to the film part and details.
fn work_title(id: u64) -> String {
    format!("{LABEL} {id}")
}

impl ExtendedSource for Commons {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
        ]
    }
    fn content(&self, req: &Request) -> Result<Page, Failure> {
        let id = work(&req.work_key)?;
        if req.cursor.is_some() || req.part_key.is_some() || req.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::playback_catalog(&req.work_key, "movie", format!("{LABEL} {id}")).into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let id = work(&req.work_key)?;
        if req.cursor.is_some() || req.asset_key.is_some() && req.part_key.is_none() {
            return Err(Failure::Unsupported);
        }
        let row = metadata(id)?;
        let (info, item, _) = check(&row, id)?;
        let edition = Edition::movie();
        let segment = edition.segment("main", tracks(info)?);
        let part = edition.part("film", &item.title, vec![segment]);
        let page = Page {
            work: edition.work(&req.work_key, &work_title(id), vec![part]),
            next_cursor: None,
        };
        omnira_source_sdk::templates::media::select_page(req, page, |_| Err(Failure::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn identifiers_and_queries_are_bounded() {
        assert_eq!(book(&key(123)), Ok(123));
        for id in ["0", "01", "+7", "../1", "3?alt", "4/"] {
            assert!(work(&format!("{PREFIX}{id}")).is_err());
        }
        assert!(query("search", 0).is_err());
        assert!(query("search", 501).is_err());
        assert!(query(" x\" OR incategory:other", 1).unwrap().ends_with(
            "x%20OR%20incategory%20other%22&prop=videoinfo&viprop=url%7Cmime%7Cmediatype&viurlwidth=320"
        ));
    }

    #[test]
    fn rejects_foreign_files_and_mismatched_derivatives() {
        assert!(thumbnail("https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/file.jpg?utm_campaign=api&token=private").is_none());
        assert!(
            upload("https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/file.webm").is_none()
        );

        for s in [
            "https://upload.wikimedia.org.other.test/wikipedia/commons/a/aa/clip.webm",
            "https://upload.wikimedia.org/wikipedia/commons/a/aa/clip.webm?token=1",
            "https://upload.wikimedia.org/wikipedia/commons/%2e%2e/file",
        ] {
            assert!(upload(s).is_none());
        }
        let info = json!({"url":format!("{UPLOAD}a/ab/Sample.ogv"),"mime":"video/ogg","derivatives":[
            {"src":format!("{UPLOAD}transcoded/a/ab/Other.ogv/Other.ogv.360p.webm"),"height":360,"type":"video/webm"},
            {"src":format!("{UPLOAD}transcoded/a/ab/Sample.ogv/Sample.ogv.480p.webm"),"height":480,"width":854,"type":"video/webm; codecs=vp9"}
        ]});
        let options = tracks(&info).unwrap();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].height, Some(480));
    }
}
