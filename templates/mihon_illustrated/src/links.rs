//! Resolve links from explicitly approved documents. No origin inference.
use super::*;

pub fn absolute(site: &Site, document: &str, raw: &str) -> ResultOf<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('#') { return Err(INVALID.into()); }
    if raw.starts_with("https://") { return site.image(raw); }
    if raw.starts_with("//") { return site.image(&format!("https:{raw}")); }
    if raw.starts_with('/') { return site.image(raw); }
    if raw.contains(':') || raw.contains('\\') { return Err(DENIED.into()); }
    let document = document.trim_start_matches('/').split('?').next().ok_or(INVALID)?;
    let mut parts: Vec<_> = document.split('/').collect();
    parts.pop();
    for part in raw.split('/') {
        match part {
            "." => {}
            ".." => { parts.pop().ok_or(DENIED)?; }
            _ => parts.push(part),
        }
    }
    site.image(&format!("/{}",parts.join("/")))
}

pub fn path(site: &Site, document: &str, raw: &str) -> ResultOf<String> {
    let url = absolute(site,document,raw)?;
    let path = url.strip_prefix(site.base()).and_then(|s| s.strip_prefix('/')).ok_or(DENIED)?;
    if path.contains('?') || path.starts_with('/') || path.len() > 220 { return Err(DENIED.into()); }
    Ok(path.into())
}
