use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.is_empty()
        || path.len() > 256
        || path
            .trim_end_matches('/')
            .split('/')
            .any(|s| s.is_empty() || !s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(raw: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    let path = url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path.into())
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        for row in document(&format!("{SITE}/"))?.select(".contentInner > figure")? {
            let Some(detail) = row.select(".detailBox")?.pop() else {
                continue;
            };
            let Some(title) = detail.select_first("h3")?.map(|el| el.text()) else {
                continue;
            };
            let Some(raw) = row
                .select_first(".imgBox a")?
                .and_then(|el| el.attr("href"))
            else {
                continue;
            };
            if title.to_lowercase().contains(&q.to_lowercase()) {
                let src = row
                    .select_first(".imgBox a > img")?
                    .and_then(|el| el.attr("src"));
                books.push(book(&local(&raw)?, &title, src.as_deref())?);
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
    let detail = doc.select_first("#comicDetail .detailBox")?.ok_or(BAD)?;
    Ok(BookDetails {
        key,
        title: detail.select_first("h3")?.ok_or(BAD)?.text(),
        author: detail.select_first(".author")?.map(|el| el.text()),
        description: doc.select_first(".description")?.map(|el| el.text()),
        status: Some("Ongoing".into()),
        cover_url: None,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select(".episodeBox")?.into_iter().rev() {
            let Some(page) = row.select_first(".episode-page")? else {
                continue;
            };
            let Some(label) = row.select_first("h4.episodeTitle")? else {
                continue;
            };
            let mut title = label.text();
            let number = title.parse().ok();
            let extra = page.attr("data-title").unwrap_or_default();
            if let Some(name) = extra
                .split('|')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                title.push_str(&format!(" - {name}"));
            }
            let url = local(&page.attr("data-src").ok_or(BAD)?)?;
            let (id, _) = url.rsplit_once('/').ok_or(BAD)?;
            chapters.push(chapter(path, id, &title, number)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    validate(id)?;
    Ok(Images::Direct(vec![format!("{SITE}/{id}/image")]))
}
