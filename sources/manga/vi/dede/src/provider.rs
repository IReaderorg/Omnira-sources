use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Thể loại",
    options: &[
        ("Hàn Quốc", "truyen-tranh-han-quoc"),
        ("Doujinshi", "doujinshi"),
        ("Nhật Bản", "nhat-ban"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[("Mới nhất", "latest"), ("Xem nhiều", "trending")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition(), SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "story/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let canonical = q.replacen("https://dede.city/", &format!("{SITE}/"), 1);
    if let Some(raw) = canonical.strip_prefix(&format!("{SITE}/story/")) {
        let path = format!("story/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (doc, cards, links) = if q.is_empty() {
        let sort = if mode == "popular" {
            "trending"
        } else {
            SORT.selected(filters)?.unwrap_or("latest")
        };
        let route = if matches!(mode, "popular" | "latest") {
            "category".to_owned()
        } else {
            format!(
                "category/{}",
                CATEGORY
                    .selected(filters)?
                    .unwrap_or("truyen-tranh-han-quoc")
            )
        };
        (
            document(&format!("{SITE}/{route}?type={sort}&page={n}"))?,
            ".list-comic .comic-item",
            "a.comic-item__title",
        )
    } else {
        let v = xhr_json(&format!(
            "{SITE}/api/v1/search-comic?q={}",
            encode(q.trim())
        ))?;
        if v["status"] != true {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        (
            Node::parse(v["html"].as_str().ok_or(BAD)?)?,
            ".searchBox__result-item",
            "a.searchBox__result-thumb",
        )
    };
    let mut books = vec![];
    for row in doc.select(cards)? {
        let Some(link) = row.select_first(links)? else {
            continue;
        };
        let path = href(&link)?;
        if validate(&path).is_err() {
            continue;
        }
        let title = if q.is_empty() {
            link.text()
        } else {
            attr(&row, "a.searchBox__result-title", "title")?.ok_or(BAD)?
        };
        let img = if q.is_empty() {
            "a.comic-item__thumb img"
        } else {
            "img"
        };
        books.push(book(&path, &title, attr(&row, img, "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: q.is_empty() && doc.select_first(".pagination a[rel=next][href]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    let mut author = None;
    for row in doc.select(".if-desc__rating")? {
        let value = field(&row, ".if-desc-info")?.filter(|s| s != "N/A");
        match field(&row, ".if-desc-title")?.as_deref() {
            Some("Tác giả") => author = value,
            Some("Trạng thái") => status = value,
            _ => {}
        }
    }
    let mut description = None;
    for section in doc.select(".if-left-container")? {
        if field(&section, ".h3-title")?.as_deref() == Some("Tóm tắt") {
            description = field(&section, ".if-left__desc")?;
        }
    }
    let mut genres = vec![];
    for tag in doc.select(".breadcumb_child a.breadcrumb-item[href*='/category/'], .if-desc__tag .if-desc-info a.story-info__tags-item")? {
        let value = tag.text();
        if !genres.contains(&value) { genres.push(value); }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".if-desc__title h1")?
            .or(field(&doc, "h1.h3-title")?)
            .ok_or(BAD)?,
        author,
        description,
        genres,
        status,
        cover_url: cover(attr(&doc, ".if-thumbnail-img img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, ".story-chapter__item a.story-chapter__link", |a| {
        a.attr("title").ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".chapter-content img", &["data-src", "src"], false)
}
