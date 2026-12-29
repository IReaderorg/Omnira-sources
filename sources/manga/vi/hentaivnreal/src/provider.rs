use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[
        ("Tất cả", ""),
        ("Đang tiến hành", "ongoing"),
        ("Hoàn thành", "completed"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Phù hợp nhất", ""),
        ("Mới nhất", "latest"),
        ("Cũ nhất", "oldest"),
        ("Xem nhiều nhất ngày", "viewed-day"),
        ("Xem nhiều nhất tuần", "viewed-week"),
        ("Xem nhiều nhất tháng", "viewed-month"),
        ("Xem nhiều nhất tất cả", "most-viewed"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tìm trong",
    options: &[
        ("Tất cả", "all"),
        ("Tên truyện", "title"),
        ("Tác giả", "author"),
        ("Nhóm dịch", "translator"),
        ("Nhân vật", "character"),
        ("Doujinshi", "doujinshi"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        SORT.definition(),
        TYPE.definition(),
        FilterDef::Text {
            id: "include".into(),
            label: "Thể loại".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Loại trừ".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let path = format!(
            "truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut args = vec![];
    if !q.trim().is_empty() {
        args.push(format!("q={}", encode(q)));
    }
    if n > 1 {
        args.push(format!("page={n}"));
    }
    match mode {
        "popular" => args.push("sort=most-viewed".into()),
        "latest" => args.push("sort=latest".into()),
        _ => {
            for key in ["include", "exclude"] {
                for slug in filter_text(filters, key)
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push(format!("{key}={}", encode(slug)));
                }
            }
            for opt in [STATUS, SORT] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    args.push(format!("{}={value}", opt.id));
                }
            }
            args.push(format!("type={}", TYPE.selected(filters)?.unwrap_or("all")));
        }
    }
    let doc = document(&format!("{SITE}/tim-kiem?{}", args.join("&")))?;
    let mut books = vec![];
    for card in doc.select(".item-list li.item")? {
        let link = card
            .select_first(".box-cover a, .box-description a")?
            .ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        let title = field(&card, ".box-description p a")?
            .or_else(|| link.attr("title"))
            .unwrap_or_else(|| link.text());
        let src = attr(&card, "img", "data-src")?.or(attr(&card, "img", "src")?);
        books.push(book(&path, &title, src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("ul.pagination a")?
            .iter()
            .any(|a| a.text().contains("Next")),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let section = doc.select_first(".page-info")?;
    let info = section.as_ref().unwrap_or(&doc);
    let mut author = None;
    let mut genres = vec![];
    let mut status = None;
    let mut description = None;
    let mut next = false;
    for row in info.select("p")? {
        if next {
            description = Some(row.text());
            next = false;
        }
        let Some(label) = field(&row, ".info")? else {
            continue;
        };
        if label.contains("Tác giả") {
            author = field(&row, "a")?;
        }
        if label.contains("Thể Loại") {
            genres = row.select("a.tag")?.iter().map(|a| a.text()).collect();
        }
        if label.contains("Tình Trạng") {
            status = Some(row.text().replace(&label, "").trim().to_string());
        }
        if label.contains("Nội dung") {
            next = true;
        }
    }
    let src = attr(&doc, ".page-ava img", "data-src")?.or(attr(&doc, ".page-ava img", "src")?);
    Ok(BookDetails {
        key,
        title: field(info, "h1")?.ok_or(BAD)?,
        cover_url: cover(src.as_deref()),
        author,
        genres,
        status,
        description,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "table.listing tr td a", |a| Ok(a.text()))
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "div[class*='xem_anhtruyen'] img",
        &["data-src", "src"],
        false,
    )
}
