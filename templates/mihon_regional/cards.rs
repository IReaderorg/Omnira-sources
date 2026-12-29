//! Single-document chapter lists shared by the Keiyoushi HTML adaptations.
use crate::{SITE, reader::*};

pub(crate) fn index(
    path: &str,
    page: u32,
    links: &str,
    name: fn(&Node) -> ResultOf<String>,
) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if page == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for link in doc.select(links)? {
            chapters.push(chapter(path, &href(&link)?, &name(&link)?, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
