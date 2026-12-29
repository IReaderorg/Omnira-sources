//! One complete work per public gallery. Preserve the host's mature gate.
use crate::{SITE, reader::*};

pub(crate) fn chapters(path: &str, page: u32, name: &str) -> ResultOf<ChapterPage> {
    let chapters = if page == 1 {
        vec![chapter(path, "1", name, Some(1.0))?]
    } else {
        vec![]
    };
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub(crate) fn gallery(path: &str, title: &str, selector: &str, attr: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}"))?;
    field(&doc, title)?.ok_or(DENIED)?;
    let mut urls = vec![];
    for node in doc.select(selector)? {
        let url = image(SITE, &node.attr(attr).ok_or(BAD)?)?;
        urls.push(url);
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
