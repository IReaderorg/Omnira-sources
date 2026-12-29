use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", ""),
        ("Truyện mới", "created"),
        ("Xem nhiều", "views"),
        ("A → Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[("Tất cả", ""), ("Hoàn thành", "completed")],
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
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("truyen/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut params = vec![];
    let path = if !q.is_empty() {
        params.push(format!("q={}", encode(q.trim())));
        "tim-kiem".to_owned()
    } else {
        let genre = filter_text(filters, "genre");
        let sort = if mode == "popular" {
            "views"
        } else {
            SORT.selected(filters)?.unwrap_or("")
        };
        if !sort.is_empty() {
            params.push(format!("sort={sort}"));
        }
        if genre.is_empty() {
            if STATUS.selected(filters)? == Some("completed") {
                params.push("status=completed".into());
            }
            "danh-sach".to_owned()
        } else {
            let doc = document(&format!("{SITE}/danh-sach"))?;
            let link = doc
                .select("a[href^='/the-loai/']")?
                .into_iter()
                .find(|el| el.text() == genre)
                .ok_or(UNSUPPORTED)?;
            let path = href(&link)?;
            work_path(&path, "the-loai/")?;
            path
        }
    };
    if n > 1 {
        params.push(format!("page={n}"));
    }
    let url = if params.is_empty() {
        format!("{SITE}/{path}")
    } else {
        format!("{SITE}/{path}?{}", params.join("&"))
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".cards .card")? {
        let Some(link) = card.select_first(".card-body h3 a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = attr(&card, ".card-img img", "src")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc.select_first(".pager a[rel=next]")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select(".detail-head .facts li")? {
        if field(&row, "span")?.is_some_and(|s| s.contains("Tác giả")) {
            author = field(&row, "b")?.filter(|s| s != "Đang cập nhật");
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".detail-head h1")?.ok_or(BAD)?,
        author,
        status: field(&doc, ".detail-head .pill")?,
        description: field(&doc, ".detail-body .desc")?,
        genres: doc
            .select(".detail-head a.chip")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(attr(&doc, ".detail-cover img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "ul.chapters li[data-n] a", |a| {
        field(a, ".ch-name")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".reader figure.page img", &["src"], false)
}
