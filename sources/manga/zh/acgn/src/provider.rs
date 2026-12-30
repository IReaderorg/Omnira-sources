//! Keiyoushi Acgn.kt. Search only titles visible in the public site
//! listing. Never forward a user's query to the external search service.
use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const LETTER: Select<'static> = Select {
    id: "letter",
    label: "字母",
    options: &[
        ("全部", ""),
        ("A", "a"),
        ("B", "b"),
        ("C", "c"),
        ("D", "d"),
        ("E", "e"),
        ("F", "f"),
        ("G", "g"),
        ("H", "h"),
        ("I", "i"),
        ("J", "j"),
        ("K", "k"),
        ("L", "l"),
        ("M", "m"),
        ("N", "n"),
        ("O", "o"),
        ("P", "p"),
        ("Q", "q"),
        ("R", "r"),
        ("S", "s"),
        ("T", "t"),
        ("U", "u"),
        ("V", "v"),
        ("W", "w"),
        ("X", "x"),
        ("Y", "y"),
        ("Z", "z"),
        ("0-9", "0-9"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "category".into(),
            label: "分類".into(),
        },
        LETTER.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let value = path
        .strip_prefix("manhua-")
        .and_then(|s| s.strip_suffix(".htm"))
        .ok_or(DENIED)?;
    work_path(value, "")
}

fn chapter_id(path: &str) -> ResultOf<&str> {
    decimal(
        path.strip_prefix("view-")
            .and_then(|s| s.strip_suffix(".htm"))
            .ok_or(DENIED)?,
    )
}

fn category(doc: &Node, label: &str) -> ResultOf<String> {
    for anchor in doc.select("#hd a[href^='/cate-']")? {
        if anchor
            .attr("title")
            .is_some_and(|s| s.trim_end_matches("漫畫") == label)
        {
            let path = href(&anchor)?;
            work_path(&path, "cate-")?;
            return Ok(path);
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let mut path = local_path(q)?;
        if path.starts_with("view-") {
            chapter_id(&path)?;
            let doc = document(&format!("{SITE}/{path}"))?;
            path = href(
                &doc.select_first("#breadcrumb a[href*='/manhua-']")?
                    .ok_or(BAD)?,
            )?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let label = filter_text(filters, "category");
    let letter = LETTER.selected(filters)?.unwrap_or_default();
    let home = format!("{SITE}/");
    let route = if !label.is_empty() {
        Some(category(&document(&home)?, label)?)
    } else if !letter.is_empty() {
        Some(format!("pinyin-{letter}.htm"))
    } else {
        None
    };
    let (doc, rows, anchor, thumb, has_next_page) = if let Some(path) = route {
        let doc = document(&format!("{SITE}/{path}?page={n}"))?;
        let more = doc.select_first(".pager a[rel=next]")?.is_some();
        (
            doc,
            "#display .content_block",
            ".list_r h2 a",
            "img.thumb",
            more,
        )
    } else {
        if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        (document(&home)?, ".tabs-panel li", "div > a", "img", false)
    };
    let mut books = vec![];
    let query = q.to_lowercase();
    let mut seen = std::collections::BTreeSet::new();
    for card in doc.select(rows)? {
        let link = card.select_first(anchor)?.ok_or(BAD)?;
        let title = link.attr("title").ok_or(BAD)?;
        if !title.to_lowercase().contains(&query) {
            continue;
        }
        let path = href(&link)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &title, attr(&card, thumb, "src")?.as_deref())?);
        }
    }
    if !q.is_empty() && books.is_empty() && !has_next_page {
        return Err(UNSUPPORTED.into());
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<(Node, String)> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let anchor = doc
        .select_first(".list_navbox h3 a[href*='/manhua-']")?
        .ok_or("source.removed")?;
    if href(&anchor)? != path {
        return Err(DENIED.into());
    }
    Ok((doc, anchor.text()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = series(path)?;
    let mut authors = vec![];
    let mut status = None;
    let mut genres = std::collections::BTreeSet::new();
    for row in doc.select(".load01_r li.mss")? {
        let Some(value) = row.select_first("span")? else {
            continue;
        };
        let label = row.text();
        let label = label.trim_start();
        if label.starts_with("漫畫作者") {
            authors.extend(value.select("a")?.iter().map(Node::text));
        } else if label.starts_with("漫畫狀態") {
            status = match value.text().trim() {
                "連載中" => Some("Ongoing".into()),
                "已完結" => Some("Completed".into()),
                _ => None,
            };
        } else if label.starts_with("漫畫分類") {
            genres.extend(value.select("a")?.iter().map(Node::text));
        } else if label.starts_with("漫畫類型") || label.starts_with("漫畫標籤") {
            genres.extend(
                value
                    .text()
                    .split(',')
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
            );
        }
    }
    let description = field(&doc, ".gameshows dd:last-of-type")?.map(|v| {
        v.trim_start_matches(&format!("{title}漫畫")[..])
            .trim_start_matches([' ', '，'])
            .to_owned()
    });
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        genres: genres.into_iter().collect(),
        status,
        description,
        cover_url: cover(attr(&doc, ".gameshows img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut rows = vec![];
    if n == 1 {
        let (doc, title) = series(path)?;
        publication.title = Some(title);
        let mut latest = None;
        for row in doc.select(".load01_r li.mss")? {
            let label = row.text();
            if label.trim_start().starts_with("最新收錄")
                && let Some(a) = row.select_first("span a")?
            {
                let id = chapter_id(&href(&a)?)?.to_owned();
                if let Some(date) = label
                    .split(|c: char| !c.is_ascii_digit() && c != '-')
                    .find(|s| s.len() == 10)
                {
                    latest = Some((id, format!("{date}T00:00:00+08:00")));
                }
            }
        }
        for link in doc.select("#comic_chapter li a")? {
            let href = href(&link)?;
            let id = chapter_id(&href)?;
            let mut item = chapter(path, id, &link.text(), None)?;
            if let Some((target, date)) = &latest
                && target == id
            {
                upload_dates(std::slice::from_mut(&mut item), std::slice::from_ref(date));
            }
            rows.push((id.parse::<u64>().map_err(|_| BAD)?, item));
        }
    }
    rows.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
    Ok(Index {
        page: ChapterPage {
            chapters: rows.into_iter().map(|(_, item)| item).collect(),
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/view-{}.htm", decimal(id)?))?;
    if let Some(back) = doc.select_first("#breadcrumb a[href*='/manhua-']")?
        && href(&back)? != path
    {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for node in doc.select("#pic_list .pic[_src]")? {
        urls.push(image(SITE, &node.attr("_src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
