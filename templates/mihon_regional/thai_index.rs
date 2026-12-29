//! Oldest-first chapter lists with a final page link on the first document.
use crate::{SITE, reader::*};

pub(crate) fn reversed(
    path: &str,
    n: u32,
    first: &Node,
    pager: &str,
    key: &str,
    read: fn(&str, &Node) -> ResultOf<Vec<ChapterItem>>,
) -> ResultOf<ChapterPage> {
    let mut last = 1u32;
    for el in first.select(pager)? {
        let Some(raw) = el.attr(key) else { continue };
        let Some((base, args)) = raw.split_once('?') else {
            continue;
        };
        if !base.is_empty() && local_path(base).as_deref() != Ok(path) {
            continue;
        }
        let page = args
            .split('&')
            .find_map(|s| s.strip_prefix("page="))
            .and_then(|s| s.parse().ok());
        if let Some(index) = page {
            last = last.max(index);
        }
    }
    if last > 16 {
        return Err(LIMIT.into());
    }
    let end = last.saturating_sub((n - 1) * 4);
    let start = end.saturating_sub(4);
    let mut chapters = vec![];
    for index in ((start + 1)..=end).rev() {
        let items = if index == 1 {
            read(path, first)?
        } else {
            let doc = document(&format!("{SITE}/{path}?page={index}"))?;
            read(path, &doc)?
        };
        chapters.extend(items.into_iter().rev());
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: start > 0,
    })
}
