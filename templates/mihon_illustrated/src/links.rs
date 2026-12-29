//! Resolve links from explicitly approved documents. No origin inference.
use super::*;

pub fn absolute(site: &Site, document: &str, raw: &str) -> ResultOf<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('#') {
        return Err(INVALID.into());
    }
    if raw.starts_with("https://") {
        return site.image(raw);
    }
    if raw.starts_with("//") {
        return site.image(&format!("https:{raw}"));
    }
    if raw.starts_with('/') {
        return site.image(raw);
    }
    if raw.contains(':') || raw.contains('\\') {
        return Err(DENIED.into());
    }
    let document = document
        .trim_start_matches('/')
        .split('?')
        .next()
        .ok_or(INVALID)?;
    let mut parts: Vec<_> = document.split('/').collect();
    parts.pop();
    for part in raw.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop().ok_or(DENIED)?;
            }
            _ => parts.push(part),
        }
    }
    site.image(&format!("/{}", parts.join("/")))
}

pub fn path(site: &Site, document: &str, raw: &str) -> ResultOf<String> {
    let url = absolute(site, document, raw)?;
    let path = url
        .strip_prefix(site.base())
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    if path.contains('?') || path.starts_with('/') || path.len() > 220 {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

// Decode a returned form field or path component once. Callers still validate
// the resulting path against the declared origin before making any request.
pub fn decode(value: &str, form: bool) -> ResultOf<String> {
    if value.len() > 4096 {
        return Err(LIMIT.into());
    }
    let mut bytes = Vec::with_capacity(value.len());
    let mut iter = value.bytes();
    while let Some(b) = iter.next() {
        match b {
            b'%' => {
                let hi = char::from(iter.next().ok_or(INVALID)?)
                    .to_digit(16)
                    .ok_or(INVALID)?;
                let lo = char::from(iter.next().ok_or(INVALID)?)
                    .to_digit(16)
                    .ok_or(INVALID)?;
                bytes.push((16 * hi + lo) as u8);
            }
            b'+' if form => bytes.push(b' '),
            _ => bytes.push(b),
        }
    }
    let decoded = String::from_utf8(bytes).map_err(|_| INVALID)?;
    if decoded.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    Ok(decoded)
}
