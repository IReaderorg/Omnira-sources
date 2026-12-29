//! Vietnamese Keiyoushi ManhwaZ.kt variants. Distinct from the English JSON API.
use crate::{SAY, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", "latest"),
        ("Đánh giá", "rating"),
        ("Lượt xem", "views"),
        ("Mới", "new"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
        ORDER.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 400
        || path.trim_end_matches('/').split('/').any(|part| {
            part.is_empty()
                || !part
                    .chars()
                    .all(|c| c.is_alphanumeric() || "-_".contains(c))
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(url: &str) -> ResultOf<&str> {
    let path = url
        .strip_prefix(SITE)
        .unwrap_or(url)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path)
}

fn src(img: &Node) -> Option<String> {
    for key in ["data-src", "data-lazy-src", "srcset", "data-cfsrc", "src"] {
        if let Some(value) = img.attr(key).filter(|s| !s.is_empty()) {
            return Some(value.split_whitespace().next()?.to_string());
        }
    }
    None
}

fn genre(label: &str) -> ResultOf<String> {
    match label.trim() {
        "" => return Ok(String::new()),
        "completed" => return Ok("completed".into()),
        _ => {}
    }
    let doc = document(&format!("{SITE}/genre"))?;
    let selector = if SAY {
        "ul.genres-grid li a"
    } else {
        "ul.page-genres li a"
    };
    for el in doc.select(selector)? {
        let title = if SAY {
            el.select_first(".genre-meta .name")?.ok_or(BAD)?.text()
        } else {
            el.text()
        };
        if title.trim().eq_ignore_ascii_case(label.trim()) {
            let raw = el.attr("href").ok_or(BAD)?;
            return Ok(local(&raw)?.into());
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let popular = mode == "popular";
    let mut books = vec![];
    let url = if popular {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        format!("{SITE}/")
    } else if !q.is_empty() {
        let route = if SAY { "search" } else { "tim-kiem" };
        format!("{SITE}/{route}?s={}&page={n}", encode_query_component(q))
    } else {
        let tag = filters
            .iter()
            .find(|f| f.id == "genre")
            .map(|f| f.value.as_str())
            .unwrap_or_default();
        let path = genre(tag)?;
        let mut url = format!("{SITE}/{path}?");
        if path.starts_with("genre/") {
            url.push_str(&format!(
                "m_orderby={}&",
                ORDER.selected(filters)?.unwrap_or("latest")
            ));
        }
        format!("{url}page={n}")
    };
    let doc = document(&url)?;
    let (selector, title, thumb) = match (popular, SAY) {
        (true, true) => ("#slide-top > .item", ".info-item a", ".img-item img"),
        (true, false) => (".main-content .item", ".info-item a", ".img-item img"),
        _ => (".page-item-detail", ".item-summary a", ".item-thumb img"),
    };
    for el in doc.select(selector)? {
        let Some(a) = el.select_first(title)? else {
            continue;
        };
        let href = a.attr("href").ok_or(BAD)?;
        let img = el.select_first(thumb)?.as_ref().and_then(src);
        books.push(book(local(&href)?, &a.text(), img.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: !popular && doc.select_first("ul.pager a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    let mut heading = String::new();
    for entry in doc.select("div.summary-heading, div.summary-content")? {
        if entry
            .attr("class")
            .is_some_and(|s| s.contains("summary-heading"))
        {
            heading = entry.text().to_lowercase();
        } else if heading.contains("tác giả") {
            author = Some(entry.text());
        } else if heading.contains("trạng thái") {
            let raw = entry.text().to_lowercase();
            status = if raw.contains("ongoing") || raw.contains("đang ra") {
                Some("Ongoing".into())
            } else if raw.contains("completed")
                || raw.contains("hoàn thành")
                || raw.contains("truyện full")
            {
                Some("Completed".into())
            } else {
                None
            };
        }
    }
    let img = doc
        .select_first("div.summary_image img")?
        .as_ref()
        .and_then(src);
    Ok(BookDetails {
        key,
        title: doc.select_first("div.post-title h1")?.ok_or(BAD)?.text(),
        author,
        status,
        cover_url: cover(img.as_deref()),
        genres: doc
            .select("div.genres-content a[rel=tag]")?
            .iter()
            .map(Node::text)
            .collect(),
        description: doc
            .select_first("div.summary__content")?
            .map(|el| el.text()),
    })
}

fn append(path: &str, doc: &Node, chapters: &mut Vec<ChapterItem>) -> ResultOf<()> {
    for el in doc.select("li.wp-manga-chapter")? {
        let a = el.select_first("a")?.ok_or(BAD)?;
        let raw = a.attr("href").ok_or(BAD)?;
        chapters.push(chapter(path, local(&raw)?, &a.text(), None)?);
    }
    Ok(())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        append(path, &doc, &mut chapters)?;
        if SAY
            && let Some(more) = doc
                .select_first(".c-chapter-readmore")?
                .and_then(|el| el.attr("data-ajax-url"))
                .filter(|s| !s.is_empty())
        {
            let url = image(SITE, &more)?;
            if origin(&url)? != SITE {
                return Err(DENIED.into());
            }
            append(path, &document(&url)?, &mut chapters)?;
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    validate(id)?;
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("div.page-break img")? {
        urls.push(image(SITE, &src(&img).ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
