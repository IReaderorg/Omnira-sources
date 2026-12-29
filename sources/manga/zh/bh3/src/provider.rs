use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    Vec::new()
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("book/").ok_or(DENIED)?)?;
    Ok(())
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = Vec::new();
    if n == 1 {
        let doc = document(&format!("{SITE}/book"))?;
        for a in doc.select("a[href*=book]")? {
            let Some(id) = a
                .select_first("div.container")?
                .and_then(|el| el.attr("id"))
            else {
                continue;
            };
            let title = a.select_first("div.container-title")?.ok_or(BAD)?.text();
            if title.contains(q) {
                let src = a.select_first("img")?.and_then(|el| el.attr("src"));
                books.push(book(
                    &format!("book/{}", decimal(&id)?),
                    &title,
                    src.as_deref(),
                )?);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let src = doc.select_first("img.cover")?.and_then(|el| el.attr("src"));
    Ok(BookDetails {
        key,
        title: doc.select_first("div.title")?.ok_or(BAD)?.text(),
        description: doc.select_first("div.detail_info1")?.map(|el| el.text()),
        cover_url: cover(src.as_deref()),
        author: None,
        status: None,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let rows = json(&format!("{SITE}/{path}/get_chapter"))?;
        for row in array(&rows)? {
            if format!("book/{}", row["bookid"].as_u64().ok_or(BAD)?) != path {
                return Err(DENIED.into());
            }
            let id = row["chapterid"].as_u64().ok_or(BAD)?;
            chapters.push(chapter(
                path,
                &id.to_string(),
                required(&row["title"])?,
                Some(id as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/{}", decimal(id)?))?;
    let urls = doc
        .select("img.lazy.comic_img")?
        .iter()
        .map(|img| image(SITE, &img.attr("data-original").ok_or(BAD)?))
        .collect::<ResultOf<_>>()?;
    Ok(Images::Direct(urls))
}
