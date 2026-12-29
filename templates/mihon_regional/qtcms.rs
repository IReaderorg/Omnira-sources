//! Reader and chapter layout shared by the two Keiyoushi qTcms variants.
use super::{INDEX, NUMBERED};
use crate::{SITE, reader::*};

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for (position, a) in doc.select(INDEX)?.iter().rev().enumerate() {
            let route = href(a)?;
            let title = if NUMBERED {
                field(a, "span")?.unwrap_or_else(|| a.text())
            } else {
                Node::parse(&a.text())?.text()
            };
            let number = NUMBERED.then_some((position + 1) as f32);
            chapters.push(chapter(path, &route, &title, number)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("#m_r_imgbox_0 img[data-src]")? {
        let n = img
            .attr("data-index")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        urls.push((n, image(SITE, &img.attr("data-src").ok_or(BAD)?)?));
    }
    if NUMBERED {
        urls.sort_by_key(|v| v.0);
    }
    Ok(Images::Direct(urls.into_iter().map(|v| v.1).collect()))
}
