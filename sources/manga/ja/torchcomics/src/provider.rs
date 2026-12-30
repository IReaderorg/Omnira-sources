use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 256 || !s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

pub fn validate(path: &str) -> ResultOf<()> {
    let id = slug(path.strip_prefix("product/").ok_or(DENIED)?)?;
    if id == "store_information" {
        return Err(DENIED.into());
    }
    Ok(())
}

fn link(raw: &str, prefix: &str) -> ResultOf<String> {
    let path = raw.strip_prefix(SITE).unwrap_or(raw).trim_end_matches('/');
    Ok(slug(path.strip_prefix(prefix).ok_or(DENIED)?)?.into())
}

fn title(node: &Node) -> ResultOf<String> {
    let name = node.select_first("h3")?.ok_or(BAD)?.text();
    Ok(name.trim_start_matches('「').trim_end_matches('」').into())
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let listing = mode == "popular" || q == format!("{SITE}/product");
    if q.starts_with(&format!("{SITE}/product/")) {
        if n == 1 {
            let row = details(&format!("product/{}", link(q, "/product/")?))?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let url = if listing && n == 1 {
        format!("{SITE}/product")
    } else if listing {
        format!("{SITE}/product_paging?_page={}", n + 1)
    } else if n == 1 && !q.is_empty() {
        format!("{SITE}/?post_type=product&s={}", encode_query_component(q))
    } else {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    };
    for card in document(&url)?.select("article")? {
        let Some(raw) = card
            .select_first("a[href*='/product/']")?
            .and_then(|a| a.attr("href"))
        else {
            continue;
        };
        let id = link(&raw, "/product/")?;
        if id != "store_information" {
            let src = card
                .select_first("img")?
                .and_then(|img| img.attr("src"))
                .filter(|v| !v.trim().is_empty())
                .and_then(|v| join(&url, v.trim()).ok());
            books.push(book(
                &format!("product/{id}"),
                &title(&card)?,
                src.as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        has_next_page: listing && !books.is_empty(),
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let header = doc.select_first(".work_detail header")?.ok_or(BAD)?;
    let src = header
        .select_first("img")?
        .and_then(|img| img.attr("src"))
        .filter(|v| !v.trim().is_empty())
        .and_then(|v| join(&key, v.trim()).ok());
    Ok(BookDetails {
        key,
        title: title(&header)?,
        cover_url: cover(src.as_deref()),
        author: doc.select_first(".profile p.name")?.map(|el| el.text()),
        description: doc
            .select_first(".work_detail > .description")?
            .map(|el| el.text()),
        genres: vec![],
        status: Some("Ongoing".into()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let url = format!("{SITE}/{path}");
        let doc = document(&url)?;
        for row in doc.select(".episode ul li a")?.into_iter().rev() {
            let href = join(&url, row.attr("href").ok_or(BAD)?.trim())?;
            let id = link(&href, "/story/")?;
            let name = row.select_first("span")?.ok_or(BAD)?.text();
            let number = name
                .split(|c: char| !c.is_ascii_digit())
                .find(|s| !s.is_empty())
                .and_then(|s| s.parse().ok());
            chapters.push(chapter(path, &id, &name, number)?);
        }
        if chapters.is_empty()
            && let Some(header) = doc.select_first(".work_detail header")?
            && let Some(raw) = header
                .select_first("p.cover a")?
                .and_then(|a| a.attr("href"))
            && let Ok(href) = join(&url, raw.trim())
            && href.starts_with(&format!("{SITE}/story/"))
        {
            chapters.push(chapter(
                path,
                &link(&href, "/story/")?,
                &title(&header)?,
                Some(1.0),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let story = format!("{SITE}/story/{}", slug(id)?);
    let doc = document(&story)?;
    let mut urls = vec![];
    for node in doc.select(".manga_page:not(.info_page) span[img-url]")? {
        let raw = node.attr("img-url").ok_or(BAD)?;
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let mut url = join(&story, raw)?;
        if let Some(rest) = url.strip_prefix("http://") {
            url = format!("https://{rest}");
        }
        if !url.rsplit('/').next().is_some_and(|s| s.starts_with("AD")) {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}
