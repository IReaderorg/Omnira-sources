use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Lượt xem nhiều nhất (Top View)", "view_count"),
        ("Chương mới cập nhật", "latestUploadedChapter"),
        ("Mới đăng gần đây", "createdAt"),
        ("Tên truyện (A-Z)", "title"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Thứ tự",
    options: &[("Giảm dần", "desc"), ("Tăng dần", "asc")],
};

const QUALITY: &[(&str, &str)] = &[
    ("s0-rw", "Gốc WebP (Khuyên dùng - Nhanh & Nhẹ)"),
    ("s0", "Gốc nguyên bản (Original PNG/JPG)"),
    ("s1600-rw", "Tiết kiệm dữ liệu (1600px WebP)"),
    ("s1200-rw", "Tiết kiệm dữ liệu (1200px WebP)"),
];

#[derive(Default)]
pub struct Preferences;

impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![choices(
            "mangavault_image_quality",
            "quality",
            "Chất lượng ảnh chương",
            Some("s0"),
            QUALITY,
        )]
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        FilterDef::Text {
            id: "status".into(),
            label: "Trạng thái".into(),
        },
        FilterDef::Text {
            id: "language".into(),
            label: "Xuất xứ".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Thể loại".into(),
        },
    ]
}

const STATUS: &[(&str, &str)] = &[
    ("Đang tiến hành", "ongoing"),
    ("Đã hoàn thành", "completed"),
    ("Tạm ngưng", "hiatus"),
    ("Đã hủy", "cancelled"),
];
const LANGUAGE_CODES: &[(&str, &str)] = &[
    ("Manga (Nhật Bản)", "ja"),
    ("Manhwa (Hàn Quốc)", "ko"),
    ("Manhua (Trung Quốc)", "zh"),
    ("Truyện tranh Việt", "vi"),
];

fn codes(terms: &str, options: &[(&str, &str)]) -> ResultOf<Vec<String>> {
    terms
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|term| {
            options
                .iter()
                .find(|(label, value)| *label == term || *value == term)
                .map(|(_, value)| value.to_string())
                .ok_or_else(|| UNSUPPORTED.into())
        })
        .collect()
}

fn preferred(map: &Value) -> Option<&str> {
    map["vi"]
        .as_str()
        .or_else(|| map["en"].as_str())
        .or_else(|| map.as_object()?.values().find_map(Value::as_str))
}

fn relations(row: &Value) -> impl Iterator<Item = &Value> {
    row["relationships"].as_array().into_iter().flatten()
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let id = required(&row["id"])?;
    let path = format!("manga/{id}");
    validate(&path)?;
    let src = relations(row)
        .find(|r| r["type"] == "cover_art")
        .and_then(|r| r["attributes"]["fileName"].as_str())
        .map(|name| {
            if name.starts_with("http") {
                name.to_owned()
            } else {
                format!("{SITE}/covers/{id}/{name}")
            }
        });
    book(
        &path,
        preferred(&row["attributes"]["title"]).ok_or(BAD)?,
        src.as_deref(),
    )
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
        let v = json(&format!("{SITE}/chapter/{id}"))?;
        let rel = relations(&v["data"])
            .find(|r| r["type"] == "manga")
            .ok_or(BAD)?;
        let path = format!("manga/{}", required(&rel["id"])?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!(
        "{SITE}/manga?limit=20&offset={}&includes%5B%5D=cover_art",
        (u64::from(n) - 1) * 20
    );
    match mode {
        "popular" => url.push_str("&order%5Bview_count%5D=desc"),
        "latest" => url.push_str("&order%5BlatestUploadedChapter%5D=desc"),
        _ => {
            let sort = SORT.selected(filters)?.unwrap_or("view_count");
            let direction = DIRECTION.selected(filters)?.unwrap_or("desc");
            if !q.trim().is_empty() {
                url.push_str(&format!("&title={}", encode(q.trim())));
            }
            if !q.trim().is_empty() && sort == "view_count" && direction == "desc" {
                url.push_str("&order%5Brelevance%5D=desc");
            } else {
                url.push_str(&format!("&order%5B{sort}%5D={direction}"));
            }
            for (name, selection) in [
                ("status", codes(filter_text(filters, "status"), STATUS)?),
                (
                    "originalLanguage",
                    codes(filter_text(filters, "language"), LANGUAGE_CODES)?,
                ),
            ] {
                for value in selection {
                    url.push_str(&format!("&{name}%5B%5D={}", encode(&value)));
                }
            }
            for tag in filter_text(filters, "tags")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                url.push_str(&format!("&includedTags%5B%5D={}", encode(tag)));
            }
        }
    }
    let v = json(&url)?;
    let books = array(&v["data"])?
        .iter()
        .map(card)
        .collect::<ResultOf<_>>()?;
    let end = v["offset"]
        .as_u64()
        .ok_or(BAD)?
        .saturating_add(v["limit"].as_u64().ok_or(BAD)?);
    Ok(BookPage {
        books,
        has_next_page: end < v["total"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = json(&format!(
        "{SITE}/{path}?includes%5B%5D=cover_art&includes%5B%5D=author"
    ))?;
    let row = &v["data"];
    let item = card(row)?;
    if item.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    let attrs = &row["attributes"];
    let people = relations(row)
        .filter(|r| r["type"] == "author" || r["type"] == "artist")
        .filter_map(|r| r["attributes"]["name"].as_str())
        .collect::<Vec<_>>();
    let genres = attrs["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| {
            let name = &tag["attributes"]["name"];
            name["en"]
                .as_str()
                .or_else(|| name["vi"].as_str())
                .map(str::to_owned)
        })
        .collect();
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: attrs["status"].as_str().map(str::to_owned),
        description: preferred(&attrs["description"]).map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let parent = path.strip_prefix("manga/").ok_or(DENIED)?;
    let mut publication = Publication::default();
    let v = json(&format!(
        "{SITE}/{path}/feed?limit=500&order%5Bchapter%5D=desc"
    ))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&v["data"])? {
        let id = required(&row["id"])?;
        work_path(id, "")?;
        if relations(row).any(|rel| rel["type"] == "manga" && rel["id"] != parent) {
            return Err(DENIED.into());
        }
        let attrs = &row["attributes"];
        let num = required(&attrs["chapter"]).ok().filter(|s| *s != "null");
        let title = required(&attrs["title"]).ok().filter(|s| *s != "null");
        let name = match (num, title) {
            (Some(n), Some(t)) => format!("Chương {n}: {t}"),
            (Some(n), None) => format!("Chương {n}"),
            (None, t) => t.unwrap_or("Chương").to_string(),
        };
        dates.push(attrs["publishAt"].as_str().unwrap_or_default().to_owned());
        let item = chapter(path, id, &name, num.and_then(|n| n.parse().ok()))?;
        let group = relations(row)
            .find(|r| r["type"] == "scanlation_group")
            .and_then(|r| r["attributes"]["name"].as_str())
            .or_else(|| {
                relations(row)
                    .find(|r| r["type"] == "user")
                    .and_then(|r| r["attributes"]["username"].as_str())
            })
            .filter(|s| !s.trim().is_empty())
            .or_else(|| attrs["uploaderName"].as_str());
        publication.credit(&item, group);
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{SITE}/at-home/server/{id}"))?;
    let base = v["baseUrl"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{SITE}/media"));
    let hash = required(&v["chapter"]["hash"])?;
    work_path(hash, "")?;
    let saved = settings::get("mangavault_image_quality");
    let quality = saved.as_deref().unwrap_or("s0");
    if !QUALITY.iter().any(|&(value, _)| value == quality) {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for row in array(&v["chapter"]["data"])? {
        let file = required(row)?;
        work_path(file, "")?;
        urls.push(image(SITE, &format!("{base}/{quality}/{hash}/{file}"))?);
    }
    Ok(Images::Direct(urls))
}
