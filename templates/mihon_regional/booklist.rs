//! Common booklist site links, adapted from Keiyoushi Ikanmh and Woaimanhua (Apache-2.0).
use crate::provider::details;
use crate::{SITE, reader::*};

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "book/")
}

pub fn from_link(q: &str, sites: &[&str]) -> ResultOf<Option<BookPage>> {
    let Some((host, route)) = q.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return Ok(None);
    };
    if !sites.contains(&host.strip_prefix("www.").unwrap_or(host)) {
        return Ok(None);
    }
    let path = if route.starts_with("chapter/") {
        work_path(route, "chapter/")?;
        let doc = document(&format!("{SITE}/{route}"))?;
        href(
            &doc.select_first("a.view-fix-bottom-bar-item[href^='/book/']")?
                .ok_or(BAD)?,
        )?
    } else {
        route.to_owned()
    };
    validate(&path)?;
    Ok(Some(one_book(details(&path)?)))
}

pub fn information(doc: &Node, label: &str) -> ResultOf<Option<String>> {
    for row in doc.select("p.detail-main-info-author")? {
        if row.text().contains(label) {
            return Ok(field(&row, "a")?.filter(|s| s != "未知"));
        }
    }
    Ok(None)
}
