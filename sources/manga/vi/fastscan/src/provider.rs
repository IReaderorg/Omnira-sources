use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[
        ("Tất cả", "0"),
        ("Đang tiến hành", "1"),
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
        ("Ngày đăng giảm dần", "0"),
        ("Ngày đăng tăng dần", "1"),
        ("Ngày cập nhật giảm dần", "2"),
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
        STATUS.definition(),
        MINCHAPTER.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại".into(),
        },
    ]
}

const LAYOUT: Layout = Layout {
    cards: "ul.list_grid.grid > li",
    link: ".book_avatar a, .book_name a",
    name: Some(".book_name a"),
    cover: "img",
    thumbnail: &["data-src", "src"],
    heading: ".book_detail .book_other h1",
    poster: ".book_info .book_avatar img",
    tags: ".book_other ul.list01 a",
    chapter: ".list_chapter .works-chapter-item .name-chap a[href]",
    images: "#chapter_content img, .page-chapter img, img.lozad",
    fields: &["data-src", "src"],
    unique: true,
    numbered_pager: false,
};

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")?;
    decimal(path.rsplit_once('-').ok_or(DENIED)?.1).map(|_| ())
}

fn direct(path: &str) -> ResultOf<String> {
    if path
        .split_once('/')
        .is_some_and(|(_, slug)| slug.starts_with("chuong-"))
    {
        let doc = document(&format!("{SITE}/{path}"))?;
        for link in doc.select(".breadcrumb a[href]")? {
            if let Ok(route) = href(&link)
                && validate(&route).is_ok()
            {
                return Ok(route);
            }
        }
        return Err(BAD.into());
    }
    Ok(path.to_owned())
}

fn listing(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    if !q.is_empty() {
        return Ok(format!("{SITE}/tim-kiem?q={}&page={n}", encode(q)));
    }
    let filters = if mode == "search" { filters } else { &[] };
    let name = filter_text(filters, "genres");
    let category = if name.is_empty() {
        String::new()
    } else {
        let doc = document(&format!("{SITE}/"))?;
        let index = doc
            .select("a[href*='/the-loai/']")?
            .iter()
            .position(|a| a.text() == name)
            .ok_or(UNSUPPORTED)?;
        (index + 1).to_string()
    };
    let status = STATUS.selected(filters)?.unwrap_or("0");
    let min = MINCHAPTER.selected(filters)?.unwrap_or("0");
    let sort = if mode == "popular" {
        "4"
    } else {
        SORT.selected(filters)?.unwrap_or("0")
    };
    Ok(format!(
        "{SITE}/tim-kiem-nang-cao?category={category}&notcategory=&status={status}&minchapter={min}&sort={sort}&page={n}"
    ))
}

fn facts(doc: &Node) -> ResultOf<(Option<String>, Option<String>)> {
    let author = doc
        .select("p")?
        .windows(2)
        .find(|p| p[0].text().contains("Tác giả"))
        .map(|p| p[1].text());
    Ok((author, field(doc, "li.status p.col-xs-9")?))
}
