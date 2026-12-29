use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Đang ra", "ongoing"),
        ("Hoàn thành", "completed"),
    ],
};
const ADULT: Select<'static> = Select {
    id: "adult",
    label: "Explicit",
    options: &[("All", ""), ("Bỏ qua 18+", "safe"), ("Chỉ 18+", "only18")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Order",
    options: &[
        ("Mới cập nhật", "latest"),
        ("Lượt xem nhiều", "views"),
        ("Đánh giá cao", "rating"),
        ("Tên truyện (A → Z)", "az"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        ADULT.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể Loại".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Tags Truyện".into(),
        },
    ]
}

const API: &str = "https://api.daomeoden.net/api";

fn work_id(path: &str) -> ResultOf<&str> {
    decimal(path.rsplit_once('-').ok_or(DENIED)?.1)
}

fn chapter_id(route: &str) -> ResultOf<&str> {
    let segment = route.rsplit('/').next().ok_or(BAD)?;
    decimal(
        segment
            .strip_prefix("chuong-")
            .unwrap_or(segment)
            .split('-')
            .nth(1)
            .ok_or(BAD)?,
    )
}

fn title(row: &Value) -> ResultOf<&str> {
    required(&row["name"]).or_else(|_| required(&row["title"]))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")?;
    work_id(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/truyen-tranh/"))
        .or_else(|| q.strip_prefix(&format!("{SITE}/doc-truyen-tranh/")))
    {
        let path = format!(
            "truyen-tranh/{}",
            link.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{API}/search/advanced?page={n}&limit=24");
    match mode {
        "popular" => url.push_str("&sort=views"),
        "latest" => url.push_str("&sort=latest"),
        _ => {
            if !q.is_empty() {
                url.push_str(&format!("&q={}", encode(q)));
            }
            for opt in [STATUS, ADULT] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={value}", opt.id));
                }
            }
            url.push_str(&format!(
                "&sort={}",
                SORT.selected(filters)?.unwrap_or("latest")
            ));
            for key in ["genres", "tags"] {
                let value = filter_text(filters, key);
                if !value.is_empty() {
                    url.push_str(&format!("&{key}={}", encode(value)));
                }
            }
        }
    }
    let data = json(&url)?;
    let mut books = vec![];
    for row in array(&data["data"])? {
        let path = local_path(required(&row["url"])?)?;
        validate(&path)?;
        books.push(book(
            &path,
            title(row)?,
            row["images"]["cover_url"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["pagination"]["has_next"] == true,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let id = work_id(path)?;
    let data = json(&format!("{API}/manga/{id}"))?;
    let row = &data["data"];
    if let Some(value) = row["id"].as_u64()
        && value.to_string() != id
    {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    for item in ["categories", "tags"]
        .iter()
        .flat_map(|k| row[*k].as_array().into_iter().flatten())
    {
        if let Ok(name) = required(&item["name"])
            && !genres.iter().any(|s| s == name)
        {
            genres.push(name.to_owned());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title(row)?.into(),
        genres,
        cover_url: cover(row["images"]["cover_url"].as_str()),
        description: row["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text()),
        author: row["author"]
            .as_str()
            .filter(|s| *s != "Đang cập nhật")
            .map(str::to_owned),
        status: row["status"]["name"].as_str().map(str::to_owned),
    })
}

fn published(raw: &str) -> Option<String> {
    let (date, time) = raw.split_once(" - ")?;
    let mut parts = date.split('.');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some()
        || day.len() != 2
        || month.len() != 2
        || year.len() != 4
        || time.len() != 5
    {
        return None;
    }
    Some(format!("{year}-{month}-{day}T{time}:00+07:00"))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let manga = work_id(path)?;
    let data = json(&format!("{API}/manga/{manga}/chapters"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["data"])? {
        let route = local_path(required(&row["url"])?)?;
        let id = chapter_id(&route)?;
        if row["manga_id"]
            .as_u64()
            .is_some_and(|v| v.to_string() != manga)
            || row["id"].as_u64().is_some_and(|v| v.to_string() != id)
        {
            return Err(DENIED.into());
        }
        let num = row["number"].as_f64().ok_or(BAD)?;
        let name = required(&row["title"])
            .map(str::to_owned)
            .unwrap_or_else(|_| format!("Chapter {num}"));
        dates.push(
            row["updated_at"]
                .as_str()
                .and_then(published)
                .unwrap_or_default(),
        );
        chapters.push(chapter(path, &route, &name, Some(num as f32))?);
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let key = chapter_id(id)?;
    let data = json(&format!("{API}/chapters/{key}"))?;
    let parent = work_id(path)?;
    if data["data"]
        .get("id")
        .is_some_and(|v| v.as_u64().is_none_or(|n| n.to_string() != key))
        || data["data"]
            .get("manga_id")
            .is_some_and(|v| v.as_u64().is_none_or(|n| n.to_string() != parent))
    {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(
        array(&data["data"]["images"])?
            .iter()
            .map(|v| image(SITE, required(v)?))
            .collect::<ResultOf<_>>()?,
    ))
}
