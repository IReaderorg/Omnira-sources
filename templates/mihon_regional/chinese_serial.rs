//! Keiyoushi Kanman and Mkzhan. Only numeric series identifiers are
//! accepted from desktop or mobile links. The authority stays pinned.
use crate::{SITE, reader::*};

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

pub fn direct(q: &str, domain: &str) -> ResultOf<Option<BookPage>> {
    let Some((host, rest)) = q.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return Ok(None);
    };
    if host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(host)
        != domain
    {
        return Ok(None);
    }
    let id = decimal(rest.split('/').next().ok_or(DENIED)?)?;
    Ok(Some(one_book(crate::provider::details(id)?)))
}

pub fn series(id: &str) -> ResultOf<Node> {
    document(&format!("{SITE}/{}/", decimal(id)?))
}

pub fn thumbnail(src: Option<&str>) -> Option<String> {
    let src = src?;
    cover(Some(src.strip_prefix("http:").unwrap_or(src)))
}
