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
        ("0", "0"),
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
        ("Lượt xem giảm dần", "4"),
        ("Ngày đăng giảm dần", "0"),
        ("Ngày đăng tăng dần", "1"),
        ("Ngày cập nhật giảm dần", "2"),
        ("Ngày cập nhật tăng dần", "3"),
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

const GENRES: &[(&str, &str)] = &[
    ("Action", "26"),
    ("Adventure", "27"),
    ("Anime", "62"),
    ("Chuyển Sinh", "91"),
    ("Cổ Đại", "90"),
    ("Comedy", "28"),
    ("Comic", "60"),
    ("Demons", "99"),
    ("Detective", "100"),
    ("Doujinshi", "96"),
    ("Drama", "29"),
    ("Fantasy", "30"),
    ("Gender Bender", "45"),
    ("Harem", "47"),
    ("Historical", "51"),
    ("Horror", "44"),
    ("Huyền Huyễn", "468"),
    ("Isekai", "85"),
    ("Josei", "54"),
    ("Mafia", "69"),
    ("Magic", "58"),
    ("Manhua", "35"),
    ("Manhwa", "49"),
    ("Martial Arts", "41"),
    ("Military", "101"),
    ("Mystery", "39"),
    ("Ngôn Tình", "87"),
    ("One shot", "95"),
    ("Psychological", "40"),
    ("Romance", "36"),
    ("School Life", "37"),
    ("Sci-fi", "43"),
    ("Seinen", "42"),
    ("Shoujo", "38"),
    ("Shoujo Ai", "98"),
    ("Shounen", "31"),
    ("Shounen Ai", "86"),
    ("Slice of life", "46"),
    ("Sports", "57"),
    ("Supernatural", "32"),
    ("Tragedy", "52"),
    ("Trọng Sinh", "82"),
    ("Truyện Màu", "92"),
    ("Webtoon", "55"),
    ("Xuyên Không", "88"),
];

const LAYOUT: Layout = Layout {
    cards: "ul.grid > li",
    link: ".book_info .qtip a",
    name: None,
    cover: ".book_avatar img",
    thumbnail: &["src"],
    heading: "h1",
    poster: "img[itemprop='image']",
    tags: ".list01 li",
    chapter: "div.works-chapter-list div.works-chapter-item a",
    images: ".page-chapter img:not([src*='stress.gif'])",
    fields: &["src"],
    unique: false,
    numbered_pager: true,
};

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")?;
    decimal(path.rsplit_once('-').ok_or(DENIED)?.1).map(|_| ())
}

fn listing(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    let suffix = if n > 1 {
        format!("/trang-{n}")
    } else {
        String::new()
    };
    match mode {
        "popular" => return Ok(format!("{SITE}/truyen-yeu-thich{suffix}")),
        "latest" => return Ok(format!("{SITE}/truyen-moi-cap-nhat{suffix}")),
        _ if !q.is_empty() => return Ok(format!("{SITE}/tim-kiem{suffix}?q={}", encode(q))),
        _ => {}
    }
    let mut args = vec![];
    for filter in [COUNTRY, STATUS, MINCHAPTER, SORT] {
        if let Some(value) = filter.selected(filters)? {
            args.push(format!("{}={value}", filter.id));
        }
    }
    let values: Vec<_> = GENRES
        .iter()
        .map(|(label, id)| (label.to_string(), id.to_string()))
        .collect();
    let wanted = genre_ids(filter_text(filters, "genres"), &values)?;
    let excluded = genre_ids(filter_text(filters, "excluded"), &values)?;
    if !wanted.is_empty() || !excluded.is_empty() {
        args.push(format!("category={wanted}&notcategory={excluded}"));
    }
    let mut url = format!("{SITE}/tim-kiem-nang-cao{suffix}");
    if !args.is_empty() {
        url.push('?');
        url.push_str(&args.join("&"));
    }
    Ok(url)
}

fn facts(doc: &Node) -> ResultOf<(Option<String>, Option<String>)> {
    let credits: Vec<_> = doc
        .select(".list-info .org")?
        .iter()
        .map(Node::text)
        .collect();
    Ok((
        (!credits.is_empty()).then(|| credits.join(", ")),
        field(doc, ".list-info .status > p:last-child")?,
    ))
}
