// SPDX-License-Identifier: Apache-2.0
//! Only the public, unchanged-image branch of Keiyoushi lib/speedbinb,
//! SpeedBinbReader.kt and SpeedBinbInterceptor.kt at 79b9d048914d49008d943dbc4aacd8e6dea07af5.
//! No content-info service, image metadata, tile handling or viewer session.
use crate::{ORIGINS, reader::*};

fn direct(viewer: &str, value: &str) -> ResultOf<String> {
    let raw = value.trim();
    let path = raw.split('?').next().ok_or(BAD)?;
    let extension = path.rsplit_once('.').ok_or(DENIED)?.1;
    if !["jpg", "jpeg", "webp", "png", "gif"]
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
        || path.contains('%')
        || raw.contains('#')
    {
        return Err(DENIED.into());
    }
    let document = viewer.split('?').next().ok_or(DENIED)?;
    let directory = document.rsplit_once('/').ok_or(DENIED)?.0;
    image(directory, raw)
}

/// Each caller rebuilds the reader URL from a fresh member of its work index.
/// Unknown formats or a single protected slot invalidate the entire chapter.
pub fn pages(viewer: &str, doc: &Node) -> ResultOf<Images> {
    if !ORIGINS.contains(&origin(viewer)?) || doc.select_first("base[href]")?.is_some() {
        return Err(DENIED.into());
    }
    let roots = doc.select("#content")?;
    let [root] = roots.as_slice() else {
        return Err(DENIED.into());
    };
    if root.attr("data-ptbinb").is_some() || root.select_first("[data-ptbinb]")?.is_some() {
        return Err(DENIED.into());
    }
    let rows = root.select("[data-ptimg]")?;
    if rows.is_empty() {
        return Err(DENIED.into());
    }
    if rows.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut urls = Vec::with_capacity(rows.len());
    for row in rows {
        urls.push(direct(viewer, &row.attr("data-ptimg").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWER: &str = "https://books.example.org/series/2/";

    #[test]
    fn relative_page_uses_the_viewer_directory() -> ResultOf<()> {
        assert_eq!(
            direct(VIEWER, "p/3.png")?,
            "https://books.example.org/series/2/p/3.png"
        );
        assert_eq!(
            direct(VIEWER, "/images/a.webp")?,
            "https://books.example.org/images/a.webp"
        );
        Ok(())
    }

    #[test]
    fn metadata_or_transformed_image_is_not_a_direct_page() {
        for input in [
            "images/p.ptimg.json",
            "image.json?name=b.jpg",
            "a.jpg#ptbinb",
            "a.jpg#",
            "http://books.example.org/p/a.png",
            "a.ptimg.json/../a.jpg",
            "../a.jpg",
            "data:image/svg+xml,page.png",
            "%2e%2e/a.png",
            "a.svg",
            "a.gif/other",
        ] {
            assert!(direct(VIEWER, input).is_err(), "{input}");
        }
    }
}
