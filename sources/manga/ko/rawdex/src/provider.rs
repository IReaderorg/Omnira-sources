use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix("manga/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if slug.is_empty()
        || slug.len() > 256
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn absolute(base: &str, src: &str) -> ResultOf<String> {
    let url = omnira_source_sdk::host::utilities::join(base, src.trim())?;
    origin(&url)?;
    Ok(url)
}

fn local(base: &str, node: &Node) -> ResultOf<String> {
    let url = absolute(base, &node.attr("href").ok_or(BAD)?)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let url = if mode == "search" {
        let mut url = format!("{SITE}/?s={}", encode_query_component(q));
        if n > 1 {
            url.push_str(&format!("&spage={n}"));
        }
        url
    } else {
        let order = if mode == "popular" { "views" } else { "latest" };
        format!("{SITE}/manga/page/{n}/?m_orderby={order}")
    };
    let doc = match document(&url) {
        Err(e) if n > 1 && e == "source.removed" => {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        result => result?,
    };
    let mut books = vec![];
    for node in doc.select("article.rdx-library-card")? {
        let Some(link) = node.select_first(".rdx-library-card__body h2 a")? else {
            continue;
        };
        let path = local(&url, &link)?;
        validate(&path)?;
        let src = node
            .select_first(".rdx-library-card__cover img")?
            .and_then(|el| el.attr("src"))
            .and_then(|src| absolute(&url, &src).ok());
        books.push(book(&path, &link.text(), src.as_deref())?);
    }
    Ok(BookPage {
        has_next_page: !books.is_empty() && doc.select_first("a.next.page-numbers")?.is_some(),
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for pair in doc.select("dl.rdx-manga-meta div")? {
        if pair
            .select_first("dt")?
            .is_some_and(|el| el.text().eq_ignore_ascii_case("author"))
        {
            author = pair.select_first("dd")?.map(|el| el.text());
        }
    }
    let src = doc
        .select_first("img.rdx-manga-cover")?
        .and_then(|el| el.attr("src"))
        .and_then(|src| absolute(&key, &src).ok());
    Ok(BookDetails {
        key,
        title: doc
            .select_first(".rdx-manga-heading h1")?
            .ok_or(BAD)?
            .text(),
        author,
        cover_url: cover(src.as_deref()),
        status: doc.select_first(".rdx-manga-status")?.and_then(|el| {
            match el.text().to_lowercase().as_str() {
                "on-going" => Some("Ongoing".into()),
                "end" => Some("Completed".into()),
                _ => None,
            }
        }),
        genres: doc
            .select(".rdx-manga-tags a")?
            .iter()
            .map(Node::text)
            .collect(),
        description: doc.select_first(".rdx-manga-summary")?.map(|el| el.text()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let base = format!("{SITE}/{path}");
        let doc = document(&base)?;
        for link in doc.select(".rdx-chapter-list > a.rdx-chapter-row")? {
            let Some(label) = link.select_first(".rdx-chapter-row__label")? else {
                continue;
            };
            let title = label.text();
            let num = title
                .split(|c: char| !c.is_ascii_digit() && c != '.')
                .find_map(|s| s.parse().ok());
            chapters.push(chapter(path, &local(&base, &link)?, &title, num)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let base = format!("{SITE}/{id}");
    let doc = document(&base)?;
    let mut urls = vec![];
    for el in doc.select(".rdx-reader-page img")? {
        urls.push(absolute(&base, &el.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
