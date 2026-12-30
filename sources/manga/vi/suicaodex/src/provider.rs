use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Chương mới nhất", "latestChapter"),
        ("Ngày phát hành", "publishedAt"),
        ("Tên truyện", "title"),
        ("Năm", "year"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Thứ tự",
    options: &[("Giảm dần", "desc"), ("Tăng dần", "asc")],
};
const HAS_CHAPTER: Select<'static> = Select {
    id: "has_chapter",
    label: "Chương",
    options: &[
        ("Có chương", "true"),
        ("Chưa có chương", "false"),
        ("Tất cả", "all"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", ""),
        ("Đang phát hành", "ongoing"),
        ("Hoàn thành", "completed"),
        ("Tạm ngưng", "hiatus"),
        ("Đã hủy", "cancelled"),
    ],
};
const INCLUDE_MODE: Select<'static> = Select {
    id: "include_mode",
    label: "Bao gồm",
    options: &[("Tất cả (AND)", "and"), ("Ít nhất một (OR)", "or")],
};
const EXCLUDE_MODE: Select<'static> = Select {
    id: "exclude_mode",
    label: "Loại trừ",
    options: &[("Ít nhất một (OR)", "or"), ("Tất cả (AND)", "and")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        HAS_CHAPTER.definition(),
        STATUS.definition(),
        INCLUDE_MODE.definition(),
        EXCLUDE_MODE.definition(),
        FilterDef::Text {
            id: "year".into(),
            label: "Năm".into(),
        },
        FilterDef::Text {
            id: "author".into(),
            label: "Tác giả (UUID)".into(),
        },
        FilterDef::Text {
            id: "artist".into(),
            label: "Họa sĩ (UUID)".into(),
        },
        FilterDef::Text {
            id: "include".into(),
            label: "Bao gồm (ID)".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Loại trừ (ID)".into(),
        },
    ]
}

const API: &str = "https://redive.suicaodex.com/v1";

fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/chapter/")) {
        let id = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        work_path(id, "")?;
        let v = json(&format!("{API}/chapters/{id}"))?;
        let path = format!("manga/{}", required(&v["manga"]["id"])?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if mode == "popular" {
        if n == 1 {
            let doc = document(&format!("{SITE}/"))?;
            for a in doc.select(
                "section[aria-labelledby=home-manga-ranking-heading] ol > li > a[href^='/manga/']",
            )? {
                let path = href(&a)?.split('/').take(2).collect::<Vec<_>>().join("/");
                validate(&path)?;
                let title = attr(&a, "img", "alt")?
                    .or(field(&a, "span.line-clamp-2")?)
                    .ok_or(BAD)?;
                books.push(book(
                    &path,
                    title.trim_start_matches("Bìa truyện "),
                    attr(&a, "img", "src")?.as_deref(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let sort = SORT.selected(filters)?.unwrap_or("latestChapter");
    let dir = DIRECTION.selected(filters)?.unwrap_or("desc");
    let has = HAS_CHAPTER.selected(filters)?.unwrap_or("true");
    let mut url =
        format!("{API}/manga?page={n}&limit=36&sort={sort}&direction={dir}&hasChapter={has}");
    if !q.trim().is_empty() {
        url.push_str(&format!("&q={}", encode(q)));
    }
    if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&status={status}"));
    }
    let year = filter_text(filters, "year");
    if year.len() == 4 && year.bytes().all(|c| c.is_ascii_digit()) {
        url.push_str(&format!("&year={year}"));
    }
    for (key, param) in [
        ("author", "author"),
        ("artist", "artist"),
        ("include", "includeTag"),
        ("exclude", "excludeTag"),
    ] {
        for id in filter_text(filters, key)
            .split([',', ' ', '\n'])
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            if matches!(key, "author" | "artist") && !uuid(id) {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("&{param}={}", encode(id)));
        }
    }
    url.push_str(&format!(
        "&includeTagMode={}&excludeTagMode={}",
        INCLUDE_MODE.selected(filters)?.unwrap_or("and"),
        EXCLUDE_MODE.selected(filters)?.unwrap_or("or")
    ));
    let v = json(&url)?;
    for row in array(&v["data"])? {
        let path = format!("manga/{}", required(&row["id"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["cover"]["url"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: v["meta"]["page"].as_u64() < v["meta"]["totalPages"].as_u64(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = json(&format!("{API}/{path}"))?;
    if row["id"] != path.strip_prefix("manga/").ok_or(BAD)? {
        return Err(DENIED.into());
    }
    let names = |keys: &[&str]| {
        keys.iter()
            .flat_map(|k| row[*k].as_array().into_iter().flatten())
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let authors = names(&["authors", "artists"]);
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres: names(&["tags"]),
        description: row["description"].as_str().map(str::to_owned),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(row["cover"]["url"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();

    let v = json(&format!(
        "{API}/{path}/chapters?language=vi&page={n}&limit=100"
    ))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&v["data"])? {
        if row["language"].as_str().is_some_and(|s| s != "vi") {
            continue;
        }
        let id = required(&row["id"])?;
        work_path(id, "")?;
        let mut parts = vec![];
        if let Ok(volume) = required(&row["volume"]) {
            parts.push(format!("Vol. {volume}"));
        }
        let number = required(&row["number"]).ok();
        if let Some(num) = number {
            parts.push(format!("Ch. {num}"));
        }
        let mut name = parts.join(" ");
        if let Ok(title) = required(&row["title"]) {
            if !name.is_empty() {
                name.push_str(" - ");
            }
            name.push_str(title);
        }
        if name.is_empty() {
            name.push_str("Chapter");
        }
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        let item = chapter(path, id, &name, number.and_then(|s| s.parse().ok()))?;
        if let Some(groups) = row["groups"].as_array() {
            let labels = groups
                .iter()
                .filter_map(|g| required(&g["name"]).ok())
                .collect::<Vec<_>>();
            publication.credit(&item, Some(&labels.join(", ")));
        }
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: v["meta"]["page"].as_u64() < v["meta"]["totalPages"].as_u64(),
        },
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{API}/chapters/{id}"))?;
    if v["id"] != id
        || v["manga"]["id"]
            .as_str()
            .is_some_and(|key| path != format!("manga/{key}"))
    {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    let mut positions = std::collections::BTreeSet::new();
    for page in array(&v["pages"])? {
        let position = page["position"].as_i64().ok_or(BAD)?;
        if !positions.insert(position) {
            return Err(BAD.into());
        }
        let src = required(&page["url"]).or_else(|_| required(&page["replicaUrl"]))?;
        pages.push((position, image(SITE, src)?));
    }
    pages.sort_by_key(|(n, _)| *n);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
