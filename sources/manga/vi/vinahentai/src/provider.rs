use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Mới cập nhật", "updatedAt"),
        ("Xem nhiều", "views"),
        ("Đánh giá cao", "likes"),
        ("Cũ nhất", "oldest"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[
        ("Tất cả", ""),
        ("Đang tiến hành", "ongoing"),
        ("Đã hoàn thành", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-hentai/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen-hentai/")) {
        let path = format!(
            "truyen-hentai/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let search = !q.trim().is_empty();
    let url = match mode {
        "popular" => format!("{SITE}/danh-sach/?page={n}&sort=views"),
        "latest" => format!("{SITE}/danh-sach/?page={n}&sort=updatedAt"),
        _ if search => format!("{SITE}/search?page={n}&q={}", encode(q)),
        _ => {
            let genre = filter_text(filters, "genre");
            let path = if genre.is_empty() {
                "danh-sach".into()
            } else {
                work_path(genre, "")?;
                format!("genres/{genre}")
            };
            let mut url = format!(
                "{SITE}/{path}?page={n}&sort={}",
                SORT.selected(filters)?.unwrap_or("updatedAt")
            );
            if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&status={status}"));
            }
            url
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let selector = if search {
        "a.group[href^='/truyen-hentai/']"
    } else {
        ".grid a[href*='/truyen-hentai/']"
    };
    for a in doc.select(selector)? {
        let path = href(&a)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            let title = if search {
                field(&a, "h2")?
            } else {
                attr(&a, "div[title]", "title")?
            };
            books.push(book(
                &path,
                &title.ok_or(BAD)?,
                attr(&a, "img", "src")?.as_deref(),
            )?);
        }
    }
    let has_next_page = if search {
        attr(&doc, "input[type=number][max]", "max")?
            .and_then(|s| s.parse::<u32>().ok())
            .is_some_and(|max| max > n)
            || doc
                .select_first(&format!("a[href*='page={0}'], button[title*='{0}']", n + 1))?
                .is_some()
    } else {
        books.len() >= 24
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let authors = doc
        .select("a[href^='/authors/']")?
        .iter()
        .map(|el| el.text())
        .filter(|s| !s.starts_with('+'))
        .collect::<Vec<_>>();
    let src =
        attr(&doc, "img[alt*='Bìa']", "src")?.or(attr(&doc, "img[src*='story-images']", "src")?);
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        cover_url: cover(src.as_deref()),
        status: None,
        description: field(&doc, "#manga-description-section .text-txt-secondary")?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        genres: doc
            .select("a[href^='/genres/']")?
            .iter()
            .map(|el| el.text())
            .filter(|s| !s.starts_with('+'))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for a in doc.select("a.block[href^='/truyen-hentai/']")? {
        let id = href(&a)?;
        if !id.starts_with(&format!("{}/", path.trim_end_matches('/'))) {
            continue;
        }
        let title = field(&a, "span")?.unwrap_or_else(|| a.text());
        chapters.push(chapter(path, &id, &title, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let body = fetch(&format!("{SITE}/{id}"), false)?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for item in body.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '\\')) {
        if let Some((_, rest)) = item.split_once("https://")
            && rest.contains("/manga-images/")
        {
            let url = image(SITE, &format!("https://{rest}"))?;
            if seen.insert(url.clone()) {
                urls.push(url);
            }
            if urls.len() > 1024 {
                return Err(LIMIT.into());
            }
        }
    }
    Ok(Images::Direct(urls))
}
