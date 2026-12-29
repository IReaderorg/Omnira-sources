//! Numeric, single-chapter WordPress galleries. Adapted from
//! Keiyoushi Mikagogo and YiqiqiManhua (Apache-2.0).
use crate::{SITE, reader::*};

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        super::details(path)?;
        chapters.push(chapter(path, path, super::LABEL, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn lookup(q: &str) -> ResultOf<Option<BookPage>> {
    let Some((host, raw)) = q.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return Ok(None);
    };
    if host.strip_prefix("www.").unwrap_or(host)
        != SITE
            .trim_start_matches("https://")
            .trim_start_matches("www.")
    {
        return Ok(None);
    }
    Ok(Some(one_book(super::details(super::post_id(raw)?)?)))
}
