//! Internet Archive Movies Rust WASM source adapted from
//! `recloudstream/extensions@cf16b3b` (`InternetArchiveProvider`).
//! Supports ABI 1 discovery/details plus Content v1 playback index
//! (`source.content`, `source.resolve`, `source.playback_index`).
mod captions;
mod episodes;

use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, PLAYBACK_INDEX, RESOLVE},
    content::{Page, Part, Request, Track, Work},
    host::{http, utilities},
    protocol::*,
    simple::encode_query_component,
    templates::media::{self, Edition},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

const SITE: &str = "https://archive.org";
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const PAGE_SIZE: u32 = 26;

#[derive(Default)]
struct InternetArchiveMovies;

omnira_source_sdk::export_extended_source!(InternetArchiveMovies);

#[derive(Deserialize)]
struct SearchEnvelope {
    response: SearchDocs,
}

#[derive(Deserialize)]
struct SearchDocs {
    #[serde(rename = "numFound", default)]
    num_found: u64,
    #[serde(default)]
    docs: Vec<SearchDoc>,
}

#[derive(Deserialize)]
struct SearchDoc {
    identifier: String,
    #[serde(default)]
    title: Option<Value>,
    #[serde(default)]
    mediatype: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ArchiveKind {
    Movie,
    Audio,
}

impl ArchiveKind {
    fn matches_metadata(self, metadata: &Value) -> Result<(), Failure> {
        let Some(mediatype) = metadata["mediatype"].as_str() else {
            return if self == Self::Movie {
                Ok(())
            } else {
                Err(Failure::Stale)
            };
        };
        let matches = match self {
            Self::Movie => mediatype == "movies",
            Self::Audio => mediatype == "audio",
        };
        matches.then_some(()).ok_or(Failure::Stale)
    }
}

#[derive(Deserialize)]
struct MetadataEnvelope {
    #[serde(default)]
    is_dark: Value,
    #[serde(default)]
    metadata: Value,
    #[serde(default, deserialize_with = "archive_files")]
    files: Vec<ArchiveFile>,
}

// The upstream metadata mapper accepts a singleton in place of a list.
// Decode either shape through the same per-file access checks.
fn archive_files<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<ArchiveFile>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Files {
        Many(Vec<ArchiveFile>),
        One(Box<ArchiveFile>),
    }
    Ok(match Files::deserialize(d)? {
        Files::Many(files) => files,
        Files::One(file) => vec![*file],
    })
}

#[derive(Deserialize)]
struct ArchiveFile {
    name: String,
    #[serde(default)]
    private: Value,
    #[serde(default)]
    language: Option<Value>,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    original: Option<String>,
    #[serde(default)]
    length: Option<Value>,
    #[serde(default)]
    size: Option<Value>,
    #[serde(default)]
    width: Option<Value>,
    #[serde(default)]
    height: Option<Value>,
}

fn restricted(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) if n.as_u64() == Some(0) => false,
        Value::String(s) if s.eq_ignore_ascii_case("false") || s == "0" => false,
        _ => true,
    }
}

fn open_license_label(value: &Value) -> Option<&'static str> {
    let raw = value.as_str()?.trim();
    let rest = raw
        .strip_prefix("https://creativecommons.org/")
        .or_else(|| raw.strip_prefix("http://creativecommons.org/"))?;
    if rest.contains(['?', '#', '@', ':']) || rest.contains(char::is_control) {
        return None;
    }
    let path = rest.trim_end_matches('/');
    match path {
        "licenses/publicdomain" | "publicdomain/mark/1.0" => Some("Public domain"),
        "licenses/cc0/1.0" | "publicdomain/zero/1.0" => Some("CC0 1.0"),
        _ => {
            let (family, version) = path.strip_prefix("licenses/")?.split_once('/')?;
            if !matches!(family, "by" | "by-sa")
                || !matches!(version, "1.0" | "2.0" | "2.5" | "3.0" | "4.0")
            {
                return None;
            }
            Some(match (family, version) {
                ("by", "1.0") => "CC BY 1.0",
                ("by", "2.0") => "CC BY 2.0",
                ("by", "2.5") => "CC BY 2.5",
                ("by", "3.0") => "CC BY 3.0",
                ("by", _) => "CC BY 4.0",
                ("by-sa", "1.0") => "CC BY-SA 1.0",
                ("by-sa", "2.0") => "CC BY-SA 2.0",
                ("by-sa", "2.5") => "CC BY-SA 2.5",
                ("by-sa", "3.0") => "CC BY-SA 3.0",
                _ => "CC BY-SA 4.0",
            })
        }
    }
}

fn public_item(id: &str, envelope: &MetadataEnvelope) -> Result<(), Failure> {
    if restricted(&envelope.is_dark)
        || restricted(&envelope.metadata["access-restricted-item"])
        || restricted(&envelope.metadata["private"])
    {
        return Err(Failure::Permission);
    }
    if envelope
        .metadata
        .get("identifier")
        .is_some_and(|v| v.as_str() != Some(id))
    {
        return Err(Failure::Stale);
    }
    if open_license_label(&envelope.metadata["licenseurl"]).is_none() {
        return Err(Failure::Permission);
    }
    Ok(())
}

fn is_safe_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && !matches!(id, "." | "..")
        && !id.contains("..")
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn is_safe_file_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 400
        && !path.starts_with('/')
        && !path.contains(['\\', '\r', '\n', '\t', '?', '#'])
        && path
            .split('/')
            .all(|seg| !seg.is_empty() && !matches!(seg, "." | ".."))
}

fn encode_path_segments(path: &str) -> String {
    path.split('/')
        .map(encode_query_component)
        .collect::<Vec<_>>()
        .join("/")
}

fn parse_book_key(book_key: &str) -> Result<(&str, ArchiveKind), String> {
    let (id, kind) = if let Some(id) = book_key.strip_prefix("audio/") {
        (id, ArchiveKind::Audio)
    } else {
        (
            book_key
                .strip_prefix("https://archive.org/details/")
                .ok_or(DENIED)?,
            ArchiveKind::Movie,
        )
    };
    if !is_safe_identifier(id) {
        return Err(DENIED.into());
    }
    Ok((id, kind))
}

fn parse_work_key(work_key: &str) -> Result<(&str, ArchiveKind), Failure> {
    let (id, kind) = if let Some(id) = work_key.strip_prefix("audio/") {
        (id, ArchiveKind::Audio)
    } else {
        (
            work_key
                .strip_prefix("details/")
                .ok_or(Failure::Permission)?,
            ArchiveKind::Movie,
        )
    };
    if !is_safe_identifier(id) {
        return Err(Failure::Permission);
    }
    Ok((id, kind))
}

fn work_title_from_id(id: &str) -> String {
    let cleaned = id.replace(['_', '-'], " ");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Internet Archive Movies".into()
    } else {
        trimmed.to_owned()
    }
}

fn value_strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_owned()]
            }
        }
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn first_string(value: &Value) -> Option<String> {
    value_strings(value).into_iter().next()
}

fn strip_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_owned()
}

fn parse_u32_value(value: Option<&Value>) -> Option<u32> {
    match value? {
        Value::Number(n) => n
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .or_else(|| n.as_f64().filter(|v| *v >= 0.0).map(|v| v.round() as u32)),
        Value::String(s) => s.trim().parse::<u32>().ok().or_else(|| {
            s.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| *v >= 0.0)
                .map(|v| v.round() as u32)
        }),
        _ => None,
    }
}

fn parse_u64_value(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn parse_length_seconds(value: Option<&Value>) -> f64 {
    let Some(v) = value else {
        return 0.0;
    };
    match v {
        Value::Number(n) => n
            .as_f64()
            .filter(|s| s.is_finite() && *s >= 0.0)
            .unwrap_or(0.0),
        Value::String(s) => {
            let trimmed = s.trim();
            if let Ok(sec) = trimmed.parse::<f64>() {
                return if sec.is_finite() && sec >= 0.0 {
                    sec
                } else {
                    0.0
                };
            }
            let parts: Vec<&str> = trimmed.split(':').collect();
            match parts.as_slice() {
                [m, s] => {
                    let mm = m.parse::<f64>().unwrap_or(0.0);
                    let ss = s.parse::<f64>().unwrap_or(0.0);
                    (mm * 60.0 + ss).max(0.0)
                }
                [h, m, s] => {
                    let hh = h.parse::<f64>().unwrap_or(0.0);
                    let mm = m.parse::<f64>().unwrap_or(0.0);
                    let ss = s.parse::<f64>().unwrap_or(0.0);
                    (hh * 3600.0 + mm * 60.0 + ss).max(0.0)
                }
                _ => 0.0,
            }
        }
        _ => 0.0,
    }
}

fn video_format(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".mp4") {
        Some("mp4")
    } else if lower.ends_with(".m4v") {
        Some("m4v")
    } else if lower.ends_with(".webm") {
        Some("webm")
    } else if lower.ends_with(".mpg") || lower.ends_with(".mpeg") {
        Some("mpeg")
    } else if lower.ends_with(".mkv") {
        Some("mkv")
    } else if lower.ends_with(".avi") {
        Some("avi")
    } else if lower.ends_with(".ogv") {
        Some("ogv")
    } else if lower.ends_with(".ogg") {
        Some("ogg")
    } else {
        None
    }
}

fn audio_format(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".mp3") {
        Some("mp3")
    } else if lower.ends_with(".wav") {
        Some("wav")
    } else if lower.ends_with(".flac") {
        Some("flac")
    } else {
        None
    }
}

fn subtitle_format(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".vtt") {
        Some("vtt")
    } else if lower.ends_with(".srt") {
        Some("srt")
    } else {
        None
    }
}

fn cleaned_name(file_name: &str) -> String {
    let base = file_name.rsplit('/').next().unwrap_or(file_name);
    let stem = base.rsplit_once('.').map_or(base, |(s, _)| s);
    stem.replace('_', " ").trim().to_owned()
}

fn unique_group_name(file_name: &str) -> String {
    let cleaned = cleaned_name(file_name);
    let stem = cleaned
        .rsplit_once('.')
        .map_or(cleaned.as_str(), |(s, _)| s);
    // A dotted episode coordinate names a part rather than a file variant.
    let name = if episodes::numbers(&cleaned) != episodes::numbers(stem) {
        cleaned.as_str()
    } else {
        stem
    };
    name.replace("512kb", "").trim().to_owned()
}

fn sanitize_key(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() {
            out.push((b as char).to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 64 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn make_unique_key(base: String, seen: &mut HashSet<String>) -> String {
    if seen.insert(base.clone()) {
        return base;
    }
    for n in 2..=512u32 {
        let candidate = format!("{base}-{n}");
        if seen.insert(candidate.clone()) {
            return candidate;
        }
    }
    format!("{base}-x")
}

fn api_get<T: for<'de> Deserialize<'de>>(path_and_query: &str) -> Result<T, String> {
    let url = format!("{SITE}{path_and_query}");
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = http::request(&req)?;
    if response.final_url != req.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 => {}
        401 | 403 => return Err(DENIED.into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    if response.body.len() > MAX_BODY_BYTES {
        return Err("source.limit".into());
    }
    serde_json::from_str(&response.body).map_err(|_| INVALID.into())
}

fn checked_og_video(id: &str, raw: &str) -> Result<(String, &'static str), Failure> {
    let url = if raw.starts_with("/download/") {
        format!("{SITE}{raw}")
    } else {
        raw.to_owned()
    };
    let prefix = format!("{SITE}/download/{id}/");
    let path = url.strip_prefix(&prefix).ok_or(Failure::Permission)?;
    if path.is_empty() || path.contains(['?', '#', '@', '%', '\\']) || !is_safe_file_path(path) {
        return Err(Failure::Permission);
    }
    let format = video_format(path).ok_or(Failure::Unsupported)?;
    Ok((url, format))
}

fn page_og_video(id: &str) -> Result<Option<(String, &'static str)>, Failure> {
    let url = format!("{SITE}/details/{id}");
    let mut request = HostHttpRequest::get(url.clone());
    request.allow_redirects = false;
    request.use_cookies = false;
    request.headers.insert("Accept".into(), "text/html".into());
    let response = http::request(&request).map_err(|_| Failure::Network)?;
    if response.final_url != request.url {
        return Err(Failure::Permission);
    }
    match response.status {
        200 => {}
        401 | 403 => return Err(Failure::Permission),
        429 => return Err(Failure::RateLimited),
        _ => return Err(Failure::Unavailable),
    }
    if response.body.len() > MAX_BODY_BYTES {
        return Err(Failure::InvalidResponse);
    }
    let rows = utilities::html_rows(
        &response.body,
        "meta[property='og:video']",
        &[("", "content")],
        1,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let Some(raw) = rows
        .into_iter()
        .next()
        .and_then(|row| row.into_iter().next().flatten())
    else {
        return Ok(None);
    };
    checked_og_video(id, raw.trim()).map(Some)
}

fn search_archive(query: &str, sort: Option<&str>, page: u32) -> Result<BookPage, String> {
    if page == 0 || page > 500 {
        return Err("source.limit".into());
    }
    let mut qs = format!(
        "/advancedsearch.php?q={}&fl[]=identifier&fl[]=title&fl[]=mediatype&rows={PAGE_SIZE}&page={page}&output=json",
        encode_query_component(query)
    );
    if let Some(order) = sort {
        qs.push_str("&sort[]=");
        qs.push_str(&encode_query_component(order));
    }
    let res: SearchEnvelope = api_get(&qs)?;
    let mut books = Vec::with_capacity(res.response.docs.len());
    for doc in res.response.docs {
        if !is_safe_identifier(&doc.identifier) {
            continue;
        }
        let kind = match doc.mediatype.as_deref() {
            Some("movies") => ArchiveKind::Movie,
            Some("audio") => ArchiveKind::Audio,
            _ => continue,
        };
        let title = doc
            .title
            .as_ref()
            .and_then(first_string)
            .unwrap_or_else(|| doc.identifier.clone());
        books.push(BookItem {
            key: match kind {
                ArchiveKind::Movie => format!("{SITE}/details/{}", doc.identifier),
                ArchiveKind::Audio => format!("audio/{}", doc.identifier),
            },
            title,
            author: None,
            cover_url: Some(format!("{SITE}/services/img/{}", doc.identifier)),
        });
    }
    let shown = u64::from(page).saturating_mul(u64::from(PAGE_SIZE));
    Ok(BookPage {
        books,
        has_next_page: shown < res.response.num_found,
    })
}

fn quality(file: &ArchiveFile) -> Option<u32> {
    parse_u32_value(file.height.as_ref())
        .filter(|n| (1..=65_536).contains(n))
        .or_else(|| {
            // The Archive extractor also publishes quality in filenames.
            // Do not mistake a directory or a longer numeric ID for a size.
            let name = file.name.rsplit('/').next()?;
            name.split(|c: char| !c.is_ascii_alphanumeric())
                .rev()
                .find_map(|word| match word.trim_end_matches(['p', 'P']) {
                    "1080" => Some(1080),
                    "720" => Some(720),
                    "480" => Some(480),
                    _ => None,
                })
        })
}

fn build_video_track(
    id: &str,
    file: &ArchiveFile,
    format: &'static str,
    track_key: String,
    selected: Option<&str>,
) -> Track {
    let height = parse_u32_value(file.height.as_ref());
    let width = parse_u32_value(file.width.as_ref());
    let size = parse_u64_value(file.size.as_ref());
    let duration_sec = parse_length_seconds(file.length.as_ref());
    let format_label = file
        .format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(format);
    let label = match quality(file) {
        Some(h) => format!("{h}p ({format_label})"),
        None => format!("Internet Archive ({format_label})"),
    };
    let url = format!("{SITE}/download/{id}/{}", encode_path_segments(&file.name));
    let mut track = if selected.is_none() || selected == Some(track_key.as_str()) {
        Track::file(&track_key, "video", &label, url)
    } else {
        Track::deferred(&track_key, "video", &label, track_key.clone())
    };
    track.format = Some(format.into());
    track.language = captions::file_language(file).map(str::to_owned);
    if let (Some(w), Some(h)) = (
        width.filter(|v| (1..=65_536).contains(v)),
        height.filter(|v| (1..=65_536).contains(v)),
    ) {
        track.width = Some(w);
        track.height = Some(h);
    }
    track.size = size.filter(|v| *v > 0);
    if duration_sec >= 1.0 {
        track.duration_ms = Some((duration_sec * 1000.0).round() as u64);
    }
    track.seekable = true;
    track
}

fn build_audio_playback_page(
    request: &Request,
    id: &str,
    envelope: &MetadataEnvelope,
) -> Result<Page, Failure> {
    public_item(id, envelope)?;
    ArchiveKind::Audio.matches_metadata(&envelope.metadata)?;
    if request
        .part_key
        .as_deref()
        .is_some_and(|key| key != "audio")
    {
        return Err(Failure::Stale);
    }

    let mut files: Vec<(&ArchiveFile, &'static str)> = envelope
        .files
        .iter()
        .filter_map(|file| {
            (!restricted(&file.private) && is_safe_file_path(&file.name))
                .then(|| audio_format(&file.name).map(|format| (file, format)))
                .flatten()
        })
        .collect();
    if files.is_empty() {
        return Err(Failure::Unavailable);
    }
    files.sort_by(|(left, _), (right, _)| {
        parse_u64_value(right.size.as_ref())
            .unwrap_or(0)
            .cmp(&parse_u64_value(left.size.as_ref()).unwrap_or(0))
    });

    let title = first_string(&envelope.metadata["title"]).unwrap_or_else(|| id.to_owned());
    let mut groups = BTreeMap::new();
    groups.insert("audio".to_owned(), files.clone());
    let subtitles: Vec<_> = envelope
        .files
        .iter()
        .filter_map(|file| {
            (!restricted(&file.private) && is_safe_file_path(&file.name))
                .then(|| subtitle_format(&file.name).map(|format| (file, format)))
                .flatten()
        })
        .collect();
    let mut captions = captions::by_part(id, &groups, subtitles, &envelope.files)
        .remove("audio")
        .unwrap_or_default();

    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    let mut matched_asset = request.asset_key.is_none();
    for (index, (file, format)) in files.into_iter().take(16).enumerate() {
        let key = make_unique_key(
            format!("a-{}", sanitize_key(&file.name, &(index + 1).to_string())),
            &mut seen,
        );
        if request.asset_key.as_deref() == Some(key.as_str()) {
            matched_asset = true;
        }
        let format_label = file
            .format
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(format);
        let label = format!("Audio ({format_label})");
        let url = format!("{SITE}/download/{id}/{}", encode_path_segments(&file.name));
        let mut track =
            if request.asset_key.is_none() || request.asset_key.as_deref() == Some(key.as_str()) {
                Track::file(&key, "audio", &label, url)
            } else {
                Track::deferred(&key, "audio", &label, key.clone())
            };
        track.format = Some(format.into());
        track.language = captions::file_language(file).map(str::to_owned);
        track.size = parse_u64_value(file.size.as_ref()).filter(|size| *size > 0);
        let duration_sec = parse_length_seconds(file.length.as_ref());
        if duration_sec >= 1.0 {
            track.duration_ms = Some((duration_sec * 1000.0).round() as u64);
        }
        track.seekable = true;
        tracks.push(track);
    }
    if !matched_asset {
        return Err(Failure::Removed);
    }
    tracks.append(&mut captions);

    let edition = Edition::audio();
    let part = edition.part("audio", &title, vec![edition.segment("main", tracks)]);
    Ok(edition.work(&request.work_key, &title, vec![part]).into())
}

fn build_og_video_page(
    request: &Request,
    id: &str,
    envelope: &MetadataEnvelope,
) -> Result<Page, Failure> {
    let Some((url, format)) = page_og_video(id)? else {
        return Err(Failure::Unavailable);
    };
    if request
        .part_key
        .as_deref()
        .is_some_and(|key| key != "movie")
    {
        return Err(Failure::Stale);
    }
    let key = "v-og-video";
    if request
        .asset_key
        .as_deref()
        .is_some_and(|asset| asset != key)
    {
        return Err(Failure::Removed);
    }
    let file_name = url
        .strip_prefix(&format!("{SITE}/download/{id}/"))
        .ok_or(Failure::Permission)?;
    let synthetic = ArchiveFile {
        name: file_name.to_owned(),
        private: Value::Null,
        language: None,
        format: None,
        original: None,
        length: None,
        size: None,
        width: None,
        height: None,
    };
    let mut groups = BTreeMap::new();
    groups.insert("og-video".to_owned(), vec![(&synthetic, format)]);
    let subtitles: Vec<_> = envelope
        .files
        .iter()
        .filter_map(|file| {
            (!restricted(&file.private) && is_safe_file_path(&file.name))
                .then(|| subtitle_format(&file.name).map(|format| (file, format)))
                .flatten()
        })
        .collect();
    let mut captions = captions::by_part(id, &groups, subtitles, &envelope.files)
        .remove("og-video")
        .unwrap_or_default();
    let mut video = Track::file(key, "video", &format!("Internet Archive ({format})"), url);
    video.format = Some(format.into());
    video.seekable = true;
    let mut tracks = vec![video];
    tracks.append(&mut captions);
    let title = first_string(&envelope.metadata["title"]).unwrap_or_else(|| id.to_owned());
    let edition = Edition::movie();
    let part = edition.part("movie", &title, vec![edition.segment("main", tracks)]);
    Ok(edition.work(&request.work_key, &title, vec![part]).into())
}

fn build_playback_page(
    request: &Request,
    id: &str,
    kind: ArchiveKind,
    envelope: &MetadataEnvelope,
) -> Result<Page, Failure> {
    if kind == ArchiveKind::Audio {
        return build_audio_playback_page(request, id, envelope);
    }
    public_item(id, envelope)?;
    kind.matches_metadata(&envelope.metadata)?;
    let desired_part = request.part_key.as_deref();
    let selected_asset = request.asset_key.as_deref();

    let mut videos: Vec<(&ArchiveFile, &'static str)> = Vec::new();
    let mut subtitles: Vec<(&ArchiveFile, &'static str)> = Vec::new();

    for file in &envelope.files {
        if restricted(&file.private) || !is_safe_file_path(&file.name) {
            continue;
        }
        if let Some(fmt) = video_format(&file.name) {
            let duration = parse_length_seconds(file.length.as_ref());
            if duration >= 10.0 || file.length.is_none() {
                videos.push((file, fmt));
            }
        } else if let Some(sub_fmt) = subtitle_format(&file.name) {
            subtitles.push((file, sub_fmt));
        }
    }

    if videos.is_empty() {
        return build_og_video_page(request, id, envelope);
    }

    // Group renditions by their underlying episode/film stem.
    let mut groups: BTreeMap<String, Vec<(&ArchiveFile, &'static str)>> = BTreeMap::new();
    for (file, fmt) in videos {
        let group_source = file.original.as_deref().unwrap_or(&file.name);
        let group = unique_group_name(group_source);
        groups.entry(group).or_default().push((file, fmt));
    }

    let work_title = work_title_from_id(id);
    let edition = Edition::movie();
    let mut subtitle_tracks = captions::by_part(id, &groups, subtitles, &envelope.files);

    let mut parts = Vec::new();
    let mut part_keys = HashSet::new();
    let mut seasons = BTreeMap::new();
    let is_single = groups.len() == 1;

    for (idx, (group_name, mut files)) in groups.into_iter().enumerate() {
        let part_key = if is_single {
            "movie".to_owned()
        } else {
            make_unique_key(
                format!("ep-{}", sanitize_key(&group_name, &format!("{}", idx + 1))),
                &mut part_keys,
            )
        };
        if desired_part.is_some_and(|want| want != part_key) {
            continue;
        }
        files.sort_by(|(a, _), (b, _)| {
            let ah = quality(a).unwrap_or(0);
            let bh = quality(b).unwrap_or(0);
            let asz = parse_u64_value(a.size.as_ref()).unwrap_or(0);
            let bsz = parse_u64_value(b.size.as_ref()).unwrap_or(0);
            bh.cmp(&ah).then_with(|| bsz.cmp(&asz))
        });

        let mut track_keys = HashSet::new();
        let mut tracks = Vec::new();
        let mut matched_asset = selected_asset.is_none();

        for (t_idx, (file, fmt)) in files.into_iter().take(16).enumerate() {
            let t_key = make_unique_key(
                format!("v-{}", sanitize_key(&file.name, &format!("{}", t_idx + 1))),
                &mut track_keys,
            );
            if selected_asset == Some(t_key.as_str()) {
                matched_asset = true;
            }
            tracks.push(build_video_track(id, file, fmt, t_key, selected_asset));
        }

        if !matched_asset {
            return Err(Failure::Removed);
        }

        if let Some(captions) = subtitle_tracks.remove(&group_name) {
            tracks.extend(captions);
        }

        let part_title = if is_single {
            first_string(&envelope.metadata["title"]).unwrap_or_else(|| work_title.clone())
        } else if group_name.is_empty() {
            format!("Part {}", idx + 1)
        } else {
            group_name
        };

        let segment = edition.segment("main", tracks);
        let numbers = (!is_single)
            .then(|| episodes::numbers(&part_title))
            .flatten();
        let collection_key = numbers.and_then(|(s, _)| s).map(|n| {
            let season = seasons.entry(n).or_insert_with(|| {
                media::season(&format!("s{n}"), &format!("Season {n}"), Some(n))
            });
            season.key.clone()
        });
        parts.push(Part {
            key: part_key,
            collection_key,
            number: numbers.map(|(_, e)| e.to_string()),
            kind: if is_single {
                "movie".into()
            } else {
                "episode".into()
            },
            title: part_title,
            segments: vec![segment],
            ..Part::default()
        });
    }

    if parts.is_empty() {
        return Err(Failure::Removed);
    }

    let mut work = edition.work(&request.work_key, &work_title, parts);
    work.collections = seasons.into_values().collect();
    Ok(work.into())
}

fn map_failure(err: String) -> Failure {
    match err.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        "source.unsupported" => Failure::Unsupported,
        _ => Failure::Network,
    }
}

impl Source for InternetArchiveMovies {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.en.internetarchive.movies".into(),
            name: "Internet Archive Movies".into(),
            lang: "en".into(),
            version: 6,
            nsfw: false,
            base_urls: vec![SITE.into()],
            supports_latest: true,
            description: "Browse public-domain and open Internet Archive movies and audio. Only files with an approved public license can play.".into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![
            Listing {
                id: "popular".into(),
                label: "Popular Films".into(),
            },
            Listing {
                id: "latest".into(),
                label: "Latest Films".into(),
            },
            Listing {
                id: "featured".into(),
                label: "All Movies".into(),
            },
        ]
    }

    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        _filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        match listing_id {
            "popular" => search_archive(
                "collection:(feature_films) AND mediatype:(movies)",
                Some("downloads desc"),
                page,
            ),
            "latest" => search_archive(
                "collection:(feature_films) AND mediatype:(movies)",
                Some("publicdate desc"),
                page,
            ),
            "featured" => search_archive("mediatype:(movies)", None, page),
            _ => Err("source.unsupported".into()),
        }
    }

    fn search(&self, query: &str, page: u32, _filters: &[FilterValue]) -> Result<BookPage, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() || trimmed.len() > 256 {
            return Err("source.limit".into());
        }
        let full = format!("{trimmed} mediatype:(movies OR audio)");
        search_archive(&full, None, page)
    }

    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let (id, kind) = parse_book_key(book_key)?;
        let env: MetadataEnvelope = api_get(&format!("/metadata/{id}"))?;
        public_item(id, &env).map_err(String::from)?;
        kind.matches_metadata(&env.metadata).map_err(String::from)?;
        let license =
            open_license_label(&env.metadata["licenseurl"]).ok_or_else(|| DENIED.to_owned())?;
        let title = first_string(&env.metadata["title"]).unwrap_or_else(|| id.to_owned());
        let creators = value_strings(&env.metadata["creator"]);
        let author = (!creators.is_empty()).then(|| creators.join(", "));
        let description = first_string(&env.metadata["description"])
            .map(|raw| strip_html(&raw))
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s}\n\nMedia license: {license}"))
            .or_else(|| Some(format!("Media license: {license}")));
        let mut genres = Vec::new();
        for item in value_strings(&env.metadata["subject"]) {
            for piece in item.split(';') {
                let tag = piece.trim();
                if !tag.is_empty() && !genres.iter().any(|g| g == tag) {
                    genres.push(tag.to_owned());
                }
            }
        }
        Ok(BookDetails {
            key: match kind {
                ArchiveKind::Movie => format!("{SITE}/details/{id}"),
                ArchiveKind::Audio => format!("audio/{id}"),
            },
            title,
            author,
            status: Some("Completed".into()),
            cover_url: Some(format!("{SITE}/services/img/{id}")),
            description,
            genres,
        })
    }

    fn get_chapters(&self, book_key: &str, _page: Option<u32>) -> Result<ChapterPage, String> {
        let _ = parse_book_key(book_key)?;
        Ok(ChapterPage {
            chapters: Vec::new(),
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _chapter_key: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err("source.unsupported".into())
    }
}

impl ExtendedSource for InternetArchiveMovies {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
        ]
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        let (id, kind) = parse_work_key(&request.work_key)?;
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let work_kind = match kind {
            ArchiveKind::Movie => "movie",
            ArchiveKind::Audio => "audiobook",
        };
        Ok(Work::playback_catalog(&request.work_key, work_kind, work_title_from_id(id)).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        let (id, kind) = parse_work_key(&request.work_key)?;
        if request.cursor.is_some() || request.asset_key.is_some() && request.part_key.is_none() {
            return Err(Failure::Unsupported);
        }
        let env: MetadataEnvelope = api_get(&format!("/metadata/{id}")).map_err(map_failure)?;
        build_playback_page(request, id, kind, &env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_archive_identifiers_and_work_keys() {
        assert_eq!(
            parse_book_key("https://archive.org/details/TheFast_1954.rip").ok(),
            Some(("TheFast_1954.rip", ArchiveKind::Movie))
        );
        assert!(parse_book_key("https://archive.org/details/..").is_err());
        assert!(parse_book_key("https://evil.example/details/abc").is_err());

        assert_eq!(
            parse_work_key("details/classic_film").ok(),
            Some(("classic_film", ArchiveKind::Movie))
        );
        assert!(parse_work_key("other/classic_film").is_err());
    }

    #[test]
    fn parses_archive_length_formats() {
        assert!((parse_length_seconds(Some(&json!("4356.10"))) - 4356.10).abs() < 1e-6);
        assert!((parse_length_seconds(Some(&json!("01:12:30"))) - 4350.0).abs() < 1e-6);
        assert!((parse_length_seconds(Some(&json!("12:05"))) - 725.0).abs() < 1e-6);
    }

    #[test]
    fn builds_single_movie_with_qualities_and_subtitles() {
        let env: MetadataEnvelope = serde_json::from_value(json!({
            "metadata": {
                "title": "Night Classic",
                "licenseurl": "http://creativecommons.org/licenses/publicdomain/"
            },
            "files": [
                { "name": "classic.mp4", "format": "h.264", "height": "720", "width": "1280", "length": "5400", "size": "900000000" },
                { "name": "classic_512kb.mp4", "format": "512Kb MPEG4", "height": "240", "width": "320", "length": "5400", "size": "250000000", "original": "classic.mp4" },
                { "name": "classic.vtt", "format": "WebVTT" },
                { "name": "classic.ogv", "format": "Ogg Video", "length": "5400" }
            ]
        }))
        .expect("envelope");
        let req = Request {
            work_key: "details/night_classic".into(),
            ..Request::default()
        };
        let page =
            build_playback_page(&req, "night_classic", ArchiveKind::Movie, &env).expect("playback");
        assert_eq!(page.work.kind, "movie");
        assert_eq!(page.work.parts.len(), 1);
        assert_eq!(page.work.parts[0].key, "movie");
        let tracks = &page.work.parts[0].segments[0].tracks;
        assert_eq!(tracks.len(), 4);
        assert_eq!(tracks[0].height, Some(720));
        assert_eq!(tracks[1].height, Some(240));
        assert_eq!(tracks[2].format.as_deref(), Some("ogv"));
        assert_eq!(tracks[3].kind, "subtitle");
        assert_eq!(tracks[3].format.as_deref(), Some("vtt"));
    }

    #[test]
    fn unavailable_siblings_cannot_steal_or_donate_captions() {
        let env = serde_json::from_value(json!({
            "metadata": { "licenseurl": "https://creativecommons.org/licenses/by-sa/4.0/" },
            "files":[
                {"name":"Public.720p.mp4","language":["pt-BR"]},
                {"name":"Public.720p.srt","private":true},
                {"name":"Public.720p.en.vtt"},
                {"name":"Unplayable.flv"}, {"name":"Unplayable.fr.vtt"},
                {"name":"Trailer.mp4","length":4}, {"name":"Trailer.es.srt"}
            ]
        }))
        .expect("one playable film");
        let req = Request {
            work_key: "details/public".into(),
            ..Default::default()
        };
        let page =
            build_playback_page(&req, "public", ArchiveKind::Movie, &env).expect("public tracks");
        let tracks = &page.work.parts[0].segments[0].tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].label, "720p (mp4)");
        assert_eq!(tracks[0].language.as_deref(), Some("pt-BR"));
        assert!(tracks[0].height.is_none() && tracks[0].width.is_none());
        assert_eq!(tracks[1].language.as_deref(), Some("en"));
    }

    #[test]
    fn language_sidecars_bind_only_to_their_public_episode_on_reselection() {
        let env: MetadataEnvelope = serde_json::from_value(json!({
            "metadata":{
                "identifier":"serial",
                "licenseurl":"https://creativecommons.org/licenses/by-sa/4.0/"
            },
            "files":[
                {"name":"First.mp4"}, {"name":"Second.mp4"},
                {"name":"First.es.vtt"}, {"name":"Second.pt-BR.srt"},
                {"name":"First.fr.vtt","private":"true"}, {"name":"unattached.vtt"},
                {"name":"other.vtt","original":"Second.mp4","language":"uk"}
            ]
        }))
        .expect("serial metadata with public and private sidecars");
        let request = Request {
            work_key: "details/serial".into(),
            ..Default::default()
        };
        let page = build_playback_page(&request, "serial", ArchiveKind::Movie, &env)
            .expect("two-episode serial index");
        let first = &page.work.parts[0].segments[0].tracks;
        assert_eq!(first.len(), 2);
        assert_eq!(first[1].language.as_deref(), Some("es"));
        let part = Request {
            part_key: Some("ep-second".into()),
            ..request
        };
        let refreshed = build_playback_page(&part, "serial", ArchiveKind::Movie, &env)
            .expect("reselected second episode");
        let second = &refreshed.work.parts[0].segments[0].tracks;
        assert_eq!(second.len(), 3);
        assert_eq!(second[1].language.as_deref(), Some("pt-BR"));
        assert_eq!(second[2].language.as_deref(), Some("uk"));
        assert_eq!(second[1].key, page.work.parts[1].segments[0].tracks[1].key);
    }

    #[test]
    fn restricted_or_replaced_metadata_never_yields_tracks() {
        let req = Request {
            work_key: "details/film".into(),
            ..Default::default()
        };
        for (metadata, error) in [
            (json!({"identifier":"other"}), Failure::Stale),
            (
                json!({"access-restricted-item":"true"}),
                Failure::Permission,
            ),
        ] {
            let env =
                serde_json::from_value(json!({"metadata":metadata, "files":[{"name":"film.mp4"}]}))
                    .expect("well-formed metadata for the access or identity denial case");
            assert!(
                matches!(build_playback_page(&req, "film", ArchiveKind::Movie, &env), Err(err) if err == error)
            );
        }
    }

    #[test]
    fn only_public_domain_and_commercial_open_licenses_are_eligible() {
        for (license, expected) in [
            (
                "http://creativecommons.org/licenses/publicdomain/",
                Some("Public domain"),
            ),
            (
                "https://creativecommons.org/licenses/cc0/1.0/",
                Some("CC0 1.0"),
            ),
            (
                "https://creativecommons.org/licenses/by/4.0/",
                Some("CC BY 4.0"),
            ),
            (
                "https://creativecommons.org/licenses/by-sa/3.0/",
                Some("CC BY-SA 3.0"),
            ),
            ("https://creativecommons.org/licenses/by-nc-nd/4.0/", None),
            ("https://creativecommons.org/licenses/by/5.0/", None),
            (
                "https://creativecommons.org.evil.example/licenses/by/4.0/",
                None,
            ),
            ("https://example.org/public-domain", None),
        ] {
            assert_eq!(open_license_label(&json!(license)), expected, "{license}");
        }
        assert_eq!(open_license_label(&Value::Null), None);
    }

    #[test]
    fn all_public_video_extensions_are_preserved_without_audio_reclassification() {
        for (name, format) in [
            ("film.mp4", "mp4"),
            ("film.m4v", "m4v"),
            ("film.webm", "webm"),
            ("film.mpg", "mpeg"),
            ("film.mpeg", "mpeg"),
            ("film.mkv", "mkv"),
            ("film.avi", "avi"),
            ("film.ogv", "ogv"),
            ("film.ogg", "ogg"),
        ] {
            assert_eq!(video_format(name), Some(format), "{name}");
        }
        assert_eq!(video_format("track.mp3"), None);
        assert_eq!(video_format("film.flv"), None);
    }

    #[test]
    fn audio_tracks_use_audio_work_kind_and_keep_bound_captions() {
        assert_eq!(audio_format("recording.mp3"), Some("mp3"));
        assert_eq!(audio_format("recording.wav"), Some("wav"));
        assert_eq!(audio_format("recording.flac"), Some("flac"));
        assert_eq!(audio_format("recording.mp4"), None);

        let env: MetadataEnvelope = serde_json::from_value(json!({
            "metadata": {
                "identifier": "public_reading",
                "mediatype": "audio",
                "title": "Public-domain Reading",
                "licenseurl": "http://creativecommons.org/licenses/publicdomain/"
            },
            "files": [
                {"name":"public_reading.mp3","format":"MP3","length":"90","size":"9000","language":"en"},
                {"name":"public_reading.en.vtt","format":"WebVTT"}
            ]
        }))
        .expect("public audio metadata");
        let request = Request {
            work_key: "audio/public_reading".into(),
            ..Request::default()
        };
        let page = build_playback_page(&request, "public_reading", ArchiveKind::Audio, &env)
            .expect("public audio choice");
        assert_eq!(page.work.kind, "audiobook");
        assert_eq!(page.work.parts[0].segments[0].kind, "audio");
        let tracks = &page.work.parts[0].segments[0].tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].kind, "audio");
        assert_eq!(tracks[0].format.as_deref(), Some("mp3"));
        assert_eq!(tracks[1].kind, "subtitle");
        assert_eq!(tracks[1].language.as_deref(), Some("en"));
    }

    #[test]
    fn open_graph_fallback_stays_on_the_same_public_archive_item() {
        assert_eq!(
            checked_og_video(
                "open_film",
                "https://archive.org/download/open_film/movie.mp4"
            )
            .expect("same origin video"),
            (
                "https://archive.org/download/open_film/movie.mp4".to_owned(),
                "mp4"
            )
        );
        assert_eq!(
            checked_og_video("open_film", "/download/open_film/movie.webm")
                .expect("same origin relative video"),
            (
                "https://archive.org/download/open_film/movie.webm".to_owned(),
                "webm"
            )
        );
        for rejected in [
            "https://media.example.invalid/movie.mp4",
            "https://archive.org/download/other/movie.mp4",
            "https://archive.org/download/open_film/../movie.mp4",
            "https://archive.org/download/open_film/movie.mp4?token=private",
            "http://archive.org/download/open_film/movie.mp4",
        ] {
            assert_eq!(
                checked_og_video("open_film", rejected),
                Err(Failure::Permission),
                "{rejected}"
            );
        }
    }

    #[test]
    fn dotted_episode_numbers_stay_separate_from_quality_variants() {
        let env = serde_json::from_value(json!({
            "metadata": { "licenseurl": "https://creativecommons.org/licenses/by-sa/4.0/" },
            "files":[
                {"name":"Rain.S01E03.mp4"}, {"name":"Rain.S02E03.mp4"},
                {"name":"Rain.S02E03_512kb.mp4","original":"Rain.S02E03.mp4"}
            ]
        }))
        .expect("two seasons with a derived quality variant");
        let request = Request {
            work_key: "details/rain".into(),
            ..Default::default()
        };
        let work = build_playback_page(&request, "rain", ArchiveKind::Movie, &env)
            .expect("season index with separate episodes and renditions")
            .work;
        assert_eq!(work.parts.len(), 2);
        assert_eq!(work.collections.len(), 2);
        assert_eq!(work.parts[0].collection_key.as_deref(), Some("s1"));
        assert_eq!(work.parts[1].collection_key.as_deref(), Some("s2"));
        assert_eq!(work.parts[1].number.as_deref(), Some("3"));
        assert_eq!(work.parts[1].segments[0].tracks.len(), 2);
    }

    #[test]
    fn offline_content_matches_resolved_work_identity() {
        let req = Request {
            work_key: "details/night_classic".into(),
            ..Request::default()
        };
        let offline = InternetArchiveMovies.content(&req).expect("offline");
        assert_eq!(offline.work.key, "details/night_classic");
        assert_eq!(offline.work.kind, "movie");
        assert_eq!(offline.work.title, "night classic");
        assert_eq!(
            offline.work.metadata["omnira.playback"].values["catalog"],
            "online"
        );
    }

    #[test]
    fn omits_partial_dimensions_to_satisfy_host_contract() {
        let env: MetadataEnvelope = serde_json::from_value(json!({
            "metadata": {
                "title": "Height Only",
                "licenseurl": "https://creativecommons.org/licenses/by/4.0/"
            },
            "files": [
                { "name": "clip.mp4", "format": "h.264", "height": "480", "length": "120" }
            ]
        }))
        .expect("envelope");
        let req = Request {
            work_key: "details/height_only".into(),
            ..Request::default()
        };
        let page =
            build_playback_page(&req, "height_only", ArchiveKind::Movie, &env).expect("playback");
        let track = &page.work.parts[0].segments[0].tracks[0];
        assert_eq!((track.width, track.height), (None, None));
        assert_eq!(track.label, "480p (h.264)");
    }
}
