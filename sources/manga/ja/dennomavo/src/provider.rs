use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn param<'a>(url: &'a str, key: &str) -> ResultOf<&'a str> {
    decimal(
        url.split_once('?')
            .and_then(|(_, args)| args.split('&').find_map(|kv| kv.strip_prefix(key)))
            .ok_or(DENIED)?,
    )
}

fn authors(value: &str) -> Option<String> {
    let parts = value
        .split('×')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("title/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n != 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        let id = match path.split_once('?').ok_or(DENIED)?.0 {
            "title.php" => param(path, "title=")?.into(),
            "pcviewer.php" | "viewer.php" => {
                let viewer = document(&format!("{SITE}/viewer.php?id={}", param(path, "id=")?))?;
                let href = viewer
                    .select_first("#menu a[href^='title.php']")?
                    .and_then(|a| a.attr("href"))
                    .ok_or(BAD)?;
                param(&href, "title=")?.to_string()
            }
            _ => return Err(DENIED.into()),
        };
        let row = details(&format!("title/{id}"))?;
        books.push(BookItem {
            key: row.key,
            title: row.title,
            author: row.author,
            cover_url: row.cover_url,
        });
    } else {
        let url = if mode == "popular" {
            format!("{SITE}/all-list.php")
        } else {
            format!("{SITE}/search.php?keywords={}", encode_query_component(q))
        };
        for card in document(&url)?.select("a[href^='title.php']")? {
            let Some(title) = card.select_first("p.mangatitle")? else {
                continue;
            };
            let href = card.attr("href").ok_or(BAD)?;
            let path = format!("title/{}", param(&href, "title=")?);
            let src = card.select_first("img")?.and_then(|img| img.attr("src"));
            let mut item = book(&path, &title.text(), src.as_deref())?;
            item.author = card
                .select_first("p.authors")?
                .and_then(|el| authors(&el.text()));
            books.push(item);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn load(path: &str) -> ResultOf<Node> {
    let id = decimal(path.strip_prefix("title/").ok_or(DENIED)?)?;
    document(&format!("{SITE}/title.php?title={id}"))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = load(path)?;
    let header = doc.select_first("#menu span")?.ok_or(BAD)?;
    let title = header.select_first("strong")?.ok_or(BAD)?.text();
    let src = doc
        .select_first("h2 > img")?
        .and_then(|img| img.attr("src"));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        author: authors(&header.text().replacen(&title, "", 1)),
        title,
        cover_url: cover(src.as_deref()),
        genres: vec![],
        status: None,
        description: doc.select_first("div.description")?.map(|el| el.text()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for a in load(path)?.select("#title ul.manga > a[href^='viewer.php']")? {
            let url = a.attr("href").ok_or(BAD)?;
            let title = a.select_first("p.mangatitle")?.ok_or(BAD)?.text();
            chapters.push(chapter(path, param(&url, "id=")?, &title, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/viewer.php?id={}", decimal(id)?))?;
    let mut urls = vec![];
    for img in doc.select("div.page img.img-responsive")? {
        let src = img
            .attr("data-original")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        urls.push(image(SITE, &src)?);
    }
    Ok(Images::Direct(urls))
}
