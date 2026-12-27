//! Shared by the two local guests. Every online entry point rechecks the
//! record. Installation, origin grants and redirects remain host decisions.
use nextreader_source_sdk::{capabilities::Failure, host::http, protocol::HostHttpRequest};
use serde_json::Value;

pub const ORIGIN: &str = "https://archive.org";
pub const SERVICE: &str = "org.nextreader.local.archive.screen.media";
pub const LIMIT: usize = 512;

pub fn identifier(value: &str) -> Result<&str, Failure> {
    if value.is_empty()
        || value.len() > 140
        || value.starts_with('.')
        || value.contains("..")
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(Failure::Permission);
    }
    Ok(value)
}

pub fn get(path: &str) -> Result<Value, Failure> {
    let mut req = HostHttpRequest::get(format!("{ORIGIN}{path}"));
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = http::request(&req).map_err(|error| match error.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    })?;
    if response.final_url != req.url {
        return Err(Failure::Permission);
    }
    match response.status {
        200 => {}
        401 | 403 | 451 => return Err(Failure::Permission),
        404 | 410 => return Err(Failure::Removed),
        429 => return Err(Failure::RateLimited),
        _ => return Err(Failure::Unavailable),
    }
    if response.body.len() > 2 * 1024 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str(&response.body).map_err(|_| Failure::InvalidResponse)
}

// A single explicit statement is required. Never choose one of conflicting licenses.
pub fn text(value: &Value) -> Option<&str> {
    let raw = match value {
        Value::Array(items) if items.len() == 1 => items[0].as_str()?,
        _ => value.as_str()?,
    };
    let s = raw.trim();
    (!s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)).then_some(s)
}

pub fn public(value: &Value) -> bool {
    value.is_object()
        && [
            "is_dark",
            "dark",
            "private",
            "restricted",
            "access-restricted-item",
            "access_restricted_item",
            "noindex",
            "login-required",
            "is_access_restricted",
        ]
        .iter()
        .all(|k| match value.get(*k) {
            None | Some(Value::Bool(false)) => true,
            Some(v) => {
                v.as_u64() == Some(0)
                    || v.as_str()
                        .is_some_and(|s| s == "0" || s.eq_ignore_ascii_case("false"))
            }
        })
}

pub fn license(record: &Value) -> Option<&str> {
    let url = text(&record["licenseurl"])?;
    let license = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    matches!(
        license.strip_suffix('/').unwrap_or(license),
        "creativecommons.org/licenses/by/4.0" | "creativecommons.org/licenses/by-sa/4.0"
    )
    .then_some(url)
}

pub fn eligible(record: &Value) -> bool {
    public(record)
        && record["mediatype"].as_str() == Some("movies")
        && license(record).is_some()
        && text(&record["creator"]).is_some()
}

pub fn metadata(id: &str) -> Result<Value, Failure> {
    let envelope = get(&format!("/metadata/{}", identifier(id)?))?;
    let record = &envelope["metadata"];
    if record["identifier"].as_str() != Some(id) {
        return Err(Failure::Stale);
    }
    if !public(&envelope) || !eligible(record) {
        return Err(Failure::Permission);
    }
    if text(&record["title"]).is_none()
        || envelope["files"]
            .as_array()
            .is_none_or(|rows| rows.len() > 4096)
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(envelope)
}

pub fn file_name(file: &Value) -> Option<&str> {
    let name = file["name"].as_str()?;
    (public(file)
        && name.len() <= 400
        && !name.contains(['\\', '?', '#', '%', ':'])
        && !name.chars().any(char::is_control)
        && name
            .split('/')
            .all(|s| !s.is_empty() && !s.starts_with('.') && s.trim() == s))
    .then_some(name)
}

// Preserve the identity supplied by the archive. Never use an ordinal, a
// human title or the eventual redirect destination as a selection key.
pub fn file_id(file: &Value) -> Option<&str> {
    file["sha1"].as_str().filter(|s| valid_id(s))
}

fn valid_id(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// The archive ID may contain dots. Only the last component is the original's
// exact identity. No part of a filename or playback URL enters the handle.
pub fn selection(handle: &str) -> Result<(&str, &str), Failure> {
    let (item, original) = handle.rsplit_once('.').ok_or(Failure::Permission)?;
    if !valid_id(original) {
        return Err(Failure::Permission);
    }
    Ok((identifier(item)?, original))
}

pub fn permitted_file<'a>(envelope: &Value, file: &'a Value) -> Option<&'a str> {
    fn terms(url: &str) -> Option<&str> {
        url.trim_end_matches('/')
            .split_once("://")
            .map(|(_, path)| path)
    }
    if file.get("licenseurl").is_some()
        && terms(license(file)?) != terms(license(&envelope["metadata"])?)
    {
        return None;
    }
    file_name(file)
}

pub fn video(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "mp4" => Some("mp4"),
        "webm" => Some("webm"),
        _ => None,
    }
}

pub fn number(v: &Value) -> Option<u32> {
    let n = match v {
        Value::Number(n) => u32::try_from(n.as_u64()?).ok()?,
        Value::String(s) => s.parse().ok()?,
        _ => return None,
    };
    (n > 0 && n <= 65_536).then_some(n)
}

pub struct Original<'a> {
    pub source: &'a Value,
    pub name: &'a str,
    pub id: &'a str,
    pub videos: Vec<&'a Value>,
}

pub fn originals(envelope: &Value) -> Result<Vec<Original<'_>>, Failure> {
    use std::collections::{BTreeMap, HashSet};
    let rows = envelope["files"]
        .as_array()
        .ok_or(Failure::InvalidResponse)?;
    let mut by_name = BTreeMap::new();
    let mut identities = HashSet::new();
    let mut groups = Vec::new();
    let mut names = HashSet::new();
    for file in rows {
        // A public entry cannot make another file with the same locator safe.
        if let Some(name) = file["name"].as_str()
            && !names.insert(name)
        {
            return Err(Failure::InvalidResponse);
        }
        let Some(name) = permitted_file(envelope, file) else {
            continue;
        };
        if file["source"].as_str() != Some("original") {
            continue;
        }
        let Some(id) = file_id(file) else { continue };
        if !identities.insert(id) {
            return Err(Failure::InvalidResponse);
        }
        let original = Original {
            source: file,
            name,
            id,
            videos: Vec::new(),
        };
        by_name.insert(original.name, groups.len());
        groups.push(original);
    }
    for file in rows {
        let Some(name) = permitted_file(envelope, file) else {
            continue;
        };
        if video(name).is_none() || file_id(file).is_none() {
            continue;
        }
        let owner = match file["source"].as_str() {
            Some("original") => name,
            Some("derivative") => match file["original"].as_str() {
                Some(original) => original,
                None => continue,
            },
            _ => continue,
        };
        if let Some(&index) = by_name.get(owner) {
            let group = &mut groups[index];
            if group.videos.len() >= 32 {
                return Err(Failure::InvalidResponse);
            }
            group.videos.push(file);
        }
    }
    groups.retain(|group| !group.videos.is_empty());
    if groups.is_empty() || groups.len() > LIMIT {
        return Err(Failure::Unavailable);
    }
    Ok(groups)
}
