use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", "latest"),
        ("Xếp hạng", "rating"),
        ("Số lượng bookmark", "bookmark"),
        ("Tên A-Z", "name_asc"),
        ("Tên Z-A", "name_desc"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", "all"),
        ("Đang tiến hành", "Đang"),
        ("Hoàn thành", "Hoàn thành"),
    ],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Loại truyện",
    options: &[
        ("Tất cả", "all"),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
    ],
};
const RANGE: Select<'static> = Select {
    id: "range",
    label: "Số chương",
    options: &[
        ("Tất cả", "all"),
        ("1 - 100 chương", "1-100"),
        ("101 - 500 chương", "101-500"),
        ("501 - 1000 chương", "501-1000"),
        ("Trên 1000 chương", "1001-plus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        KIND.definition(),
        RANGE.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại (phân cách bằng dấu phẩy)".into(),
        },
    ]
}

const GENRES: &[(&str, &str)] = &[
    ("Action", "action"),
    ("Adventure", "adventure"),
    ("Anime", "anime"),
    ("Chuyển Sinh", "chuyen-sinh"),
    ("Cổ Đại", "co-dai"),
    ("Comedy", "comedy"),
    ("Comic", "comic"),
    ("Cooking", "cooking"),
    ("Doujinshi", "doujinshi"),
    ("Drama", "drama"),
    ("Fantasy", "fantasy"),
    ("Gender Bender", "gender-bender"),
    ("Historical", "historical"),
    ("Horror", "horror"),
    ("Live action", "live-action"),
    ("Manga", "manga"),
    ("Manhua", "manhua"),
    ("Manhwa", "manhwa"),
    ("Martial Arts", "martial-arts"),
    ("Mecha", "mecha"),
    ("Mystery", "mystery"),
    ("Ngôn Tình", "ngon-tinh"),
    ("Psychological", "psychological"),
    ("Romance", "romance"),
    ("School Life", "school-life"),
    ("Sci-fi", "sci-fi"),
    ("Shoujo", "shoujo"),
    ("Shoujo Ai", "shoujo-ai"),
    ("Shounen", "shounen"),
    ("Shounen Ai", "shounen-ai"),
    ("Slice of Life", "slice-of-life"),
    ("Sports", "sports"),
    ("Supernatural", "supernatural"),
    ("Thiếu Nhi", "thieu-nhi"),
    ("Tragedy", "tragedy"),
    ("Trinh Thám", "trinh-tham"),
    ("Truyện Màu", "truyen-mau"),
    ("Truyện scan", "truyen-scan"),
    ("Tu Tiên", "tu-tien"),
    ("Webtoon", "webtoon"),
    ("Xuyên Không", "xuyen-khong"),
    ("Đam Mỹ", "dam-my"),
];

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(rest) = q.strip_prefix(&format!("{SITE}/truyen-tranh/")) {
        let path = format!("truyen-tranh/{}", rest.split('/').next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut args = vec![];
    if !q.is_empty() {
        args.push(format!("name={}", encode(q)));
    }
    args.push(format!("page={n}"));
    match mode {
        "popular" => args.push("sort=rating".into()),
        "latest" => args.push("sort=latest".into()),
        _ => {
            for (key, choice) in [
                ("sort", SORT),
                ("status", STATUS),
                ("type", KIND),
                ("chapterRange", RANGE),
            ] {
                if let Some(value) = choice.selected(filters)? {
                    args.push(format!("{key}={}", encode(value)));
                }
            }
            let mut genres = vec![];
            for name in filter_text(filters, "genres")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let (_, slug) = GENRES
                    .iter()
                    .find(|(label, slug)| *label == name || *slug == name)
                    .ok_or(UNSUPPORTED)?;
                genres.push(*slug);
            }
            if !genres.is_empty() {
                args.push(format!("genres={}", encode(&genres.join(","))));
            }
        }
    }
    let doc = document(&format!("{SITE}/tim-kiem-nang-cao?{}", args.join("&")))?;
    let mut books = vec![];
    for row in doc.select("div.grid a[href*='/truyen-tranh/']")? {
        let path = href(&row)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&row, "span.line-clamp-2")?.ok_or(BAD)?,
            attr(&row, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        has_next_page: !books.is_empty(),
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select("div, span, p")?;
    let sibling = |label: &str| {
        info.windows(2)
            .find(|pair| pair[0].text() == label)
            .map(|pair| &pair[1])
    };
    let mut genres = vec![];
    if let Some(tags) = sibling("Thể loại") {
        genres.extend(tags.select("a")?.iter().map(Node::text));
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        genres,
        author: sibling("Tác giả").map(Node::text),
        status: sibling("Trạng thái").map(Node::text),
        cover_url: cover(attr(&doc, "img[src*='/thumb/']", "src")?.as_deref()),
        description: field(&doc, "p.comic-content")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let slug = path.strip_prefix("truyen-tranh/").ok_or(DENIED)?;
    let url = format!("{SITE}/api/comics/{slug}/chapters?page={n}&per_page=100&order=desc");
    let response = xhr_json(&url)?;
    let data = &response["data"];
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        let id = required(&row["chapter_slug"])?.replace("chapter-", "chuong-");
        work_path(&id, "")?;
        chapters.push(chapter(path, &id, required(&row["chapter_name"])?, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: u64::from(n) < data["last_page"].as_u64().unwrap_or(1),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    linked_images(&format!("{path}/{id}"), "div.center img", &["src"], false)
}
