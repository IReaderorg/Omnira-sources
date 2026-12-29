use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const COUNTRY: Select<'static> = Select {
    id: "country",
    label: "Quốc gia",
    options: &[
        ("Tất cả", "0"),
        ("Trung Quốc", "1"),
        ("Việt Nam", "2"),
        ("Hàn Quốc", "3"),
        ("Nhật Bản", "4"),
        ("Mỹ", "5"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[
        ("Tất cả", "-1"),
        ("Đang tiến hành", "0"),
        ("Hoàn thành", "2"),
    ],
};
const MINCHAPTER: Select<'static> = Select {
    id: "minchapter",
    label: "Số lượng chương",
    options: &[
        ("> 0", "0"),
        (">= 50", "50"),
        (">= 100", "100"),
        (">= 200", "200"),
        (">= 300", "300"),
        (">= 400", "400"),
        (">= 500", "500"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Ngày cập nhật giảm dần", "2"),
        ("Ngày đăng giảm dần", "0"),
        ("Ngày đăng tăng dần", "1"),
        ("Ngày cập nhật tăng dần", "3"),
        ("Lượt xem giảm dần", "4"),
        ("Lượt xem tăng dần", "5"),
    ],
};

#[path = "../../../../../templates/mihon_regional/truyen_grid.rs"]
mod grid;
use grid::Layout;
pub use grid::{catalog, chapters, details, images};

pub fn filters() -> Vec<FilterDef> {
    vec![
        COUNTRY.definition(),
        STATUS.definition(),
        MINCHAPTER.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại".into(),
        },
        FilterDef::Text {
            id: "excluded".into(),
            label: "Loại trừ".into(),
        },
    ]
}

fn direct(path: &str) -> ResultOf<String> {
    Ok(path.split("-chap-").next().ok_or(BAD)?.to_owned())
}

fn genre_ids(input: &str, values: &[(String, String)]) -> ResultOf<String> {
    let mut ids = vec![];
    for name in input.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (_, id) = values
            .iter()
            .find(|(label, _)| label.eq_ignore_ascii_case(name))
            .ok_or(UNSUPPORTED)?;
        ids.push(decimal(id)?);
    }
    Ok(encode(&ids.join(",")))
}

const LAYOUT: Layout = Layout {
    cards: ".list_grid li",
    link: ".book_info h3 a",
    name: None,
    cover: ".book_avatar img",
    thumbnail: &["src", "data-original"],
    heading: "h1[itemprop='name']",
    poster: ".book_avatar img, img[itemprop='image']",
    tags: ".book-genres a, .list01 a",
    chapter: ".works-chapter-list .works-chapter-item a",
    images: ".page-chapter img:not([src*='stress.gif'])",
    fields: &["data-original", "data-cdn", "src"],
    unique: false,
    numbered_pager: false,
};

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")
}

fn listing(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    if !q.is_empty() {
        return Ok(format!("{SITE}/tim-kiem/trang-{n}.html?q={}", encode(q)));
    }
    let filters = if mode == "search" { filters } else { &[] };
    let status = STATUS.selected(filters)?.unwrap_or("-1");
    let country = COUNTRY.selected(filters)?.unwrap_or("0");
    let sort = if mode == "popular" {
        "4"
    } else {
        SORT.selected(filters)?.unwrap_or("2")
    };
    let min = MINCHAPTER.selected(filters)?.unwrap_or("0");
    let include = filter_text(filters, "genres");
    let exclude = filter_text(filters, "excluded");
    let mut values = vec![];
    if !include.is_empty() || !exclude.is_empty() {
        let doc = document(&format!("{SITE}/tim-kiem-nang-cao.html"))?;
        for row in doc.select(".advsearch-form .genre-list .genre-item")? {
            if let Some(id) = attr(&row, "span[data-id]", "data-id")? {
                values.push((row.text(), id));
            }
        }
    }
    let wanted = genre_ids(include, &values)?;
    let excluded = genre_ids(exclude, &values)?;
    Ok(format!(
        "{SITE}/tim-kiem-nang-cao/trang-{n}.html?status={status}&country={country}&sort={sort}&category={wanted}&notcategory={excluded}&minchapter={min}"
    ))
}

fn facts(doc: &Node) -> ResultOf<(Option<String>, Option<String>)> {
    let mut author = None;
    let mut status = None;
    for item in doc.select(".book-counts li")? {
        let label = field(&item, ".book-counts__label")?.unwrap_or_default();
        if label.contains("Tác giả") {
            author = field(&item, ".book-counts__value")?;
        } else if label.contains("Tình trạng") {
            status = field(&item, ".book-counts__value")?;
        }
    }
    Ok((author, status))
}
