use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;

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
    let src = doc
        .select_first("img.cover")?
        .and_then(|el| el.attr("src"))
        .filter(|v| !v.trim().is_empty())
        .and_then(|v| join(&key, v.trim()).ok());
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

// BH3 publishes local wall time without an offset. Interpret it in the
// publisher's timezone, independent of the reader's local settings.
fn local_date(value: &str) -> Option<String> {
    let (day, time) = value.trim().split_once(' ')?;
    if day.len() != 10 || time.len() != 8 {
        return None;
    }
    Some(format!("{day}T{time}+08:00"))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let mut dates = vec![];
        let rows = xhr_json(&format!("{SITE}/{path}/get_chapter"))?;
        for row in array(&rows)? {
            if format!("book/{}", row["bookid"].as_u64().ok_or(BAD)?) != path {
                return Err(DENIED.into());
            }
            let id = row["chapterid"].as_u64().ok_or(BAD)?;
            dates.push(
                row["timestamp"]
                    .as_str()
                    .and_then(local_date)
                    .unwrap_or_default(),
            );
            chapters.push(chapter(
                path,
                &id.to_string(),
                required(&row["title"])?,
                Some(id as f32),
            )?);
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{path}/{}", decimal(id)?);
    let doc = document(&url)?;
    let urls = doc
        .select("img.lazy.comic_img")?
        .iter()
        .map(|img| {
            join(
                &url,
                img.attr("data-original")
                    .filter(|v| !v.trim().is_empty())
                    .ok_or(BAD)?
                    .trim(),
            )
        })
        .collect::<ResultOf<_>>()?;
    Ok(Images::Direct(urls))
}
