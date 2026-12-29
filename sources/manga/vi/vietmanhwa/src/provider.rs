use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Đọc nhiều", "viewNumber"),
        ("Mới cập nhật", "updatedAt"),
        ("Cũ nhất", "oldest"),
        ("Đánh giá cao", "likeNumber"),
        ("Đã hoàn thành", "completed"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[
        ("Tất cả", ""),
        ("Đang tiến hành", "ongoing"),
        ("Đã hoàn thành", "completed"),
        ("Oneshot", "oneshot"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "exclude".into(),
            label: "Loại trừ".into(),
        },
        FilterDef::Text {
            id: "include".into(),
            label: "Thể loại".into(),
        },
    ]
}

const LIST: &str = "routes/danh-sach";
const SEARCH: &str = "routes/tim-kiem.nang-cao";
const SERIES: &str = "routes/manhwa-18.$slug";
const CHAPTER: &str = "routes/manhwa-18.$mangaSlug.$chapterSlug";

// React Router's first line is an indexed turbo-stream value. A repeated
// reference is charged on every expansion, including property names.
struct Turbo<'a> {
    values: &'a [Value],
    remaining: usize,
    bytes: usize,
}

impl Turbo<'_> {
    fn charge(&mut self, size: usize) -> ResultOf<()> {
        self.bytes = self.bytes.checked_sub(size).ok_or(LIMIT)?;
        Ok(())
    }

    fn read(&mut self, index: i64, depth: usize) -> ResultOf<Value> {
        if depth > 24 || self.remaining == 0 {
            return Err(LIMIT.into());
        }
        self.remaining -= 1;
        if index < 0 {
            return Ok(Value::Null);
        }
        let values = self.values;
        let value = values
            .get(usize::try_from(index).map_err(|_| BAD)?)
            .ok_or(BAD)?;
        match value {
            Value::Object(rows) => {
                let mut result = serde_json::Map::new();
                for (key, child) in rows {
                    let i = key
                        .trim_start_matches('_')
                        .parse::<usize>()
                        .map_err(|_| BAD)?;
                    let name = values.get(i).and_then(Value::as_str).ok_or(BAD)?;
                    self.charge(name.len())?;
                    let v = self.read(child.as_i64().ok_or(BAD)?, depth + 1)?;
                    if result.insert(name.to_owned(), v).is_some() {
                        return Err(BAD.into());
                    }
                }
                Ok(Value::Object(result))
            }
            Value::Array(items) if items.first().is_some_and(Value::is_string) => {
                if items.first().and_then(Value::as_str) == Some("D") {
                    Ok(Value::from(
                        items.get(1).and_then(Value::as_i64).ok_or(BAD)?,
                    ))
                } else {
                    Ok(Value::Null)
                }
            }
            Value::Array(items) => {
                if items.len() > self.remaining {
                    return Err(LIMIT.into());
                }
                let list = items
                    .iter()
                    .map(|r| self.read(r.as_i64().ok_or(BAD)?, depth + 1))
                    .collect::<ResultOf<_>>()?;
                Ok(Value::Array(list))
            }
            Value::String(s) => {
                self.charge(s.len())?;
                Ok(value.clone())
            }
            _ => Ok(value.clone()),
        }
    }
}

fn route(path: &str, name: &str, args: &str) -> ResultOf<Value> {
    let body = fetch(
        &format!("{SITE}/{path}.data?_routes={}{args}", encode(name)),
        true,
    )?;
    let values: Vec<Value> =
        serde_json::from_str(body.lines().next().ok_or(BAD)?).map_err(|_| BAD)?;
    if values.len() > 65536 {
        return Err(LIMIT.into());
    }
    let mut turbo = Turbo {
        values: &values,
        remaining: 65536,
        bytes: 2 * 1024 * 1024,
    };
    let mut payload = turbo.read(0, 0)?;
    payload
        .get_mut(name)
        .and_then(|r| r.get_mut("data"))
        .map(Value::take)
        .ok_or_else(|| BAD.into())
}

fn listing(data: &Value, authors: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    for row in array(&data[if authors { "mangas" } else { "manga" }])? {
        let path = format!("manhwa-18/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["poster"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: !authors && data["currentPage"].as_u64() < data["totalPages"].as_u64(),
    })
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manhwa-18/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manhwa-18/")) {
        let path = format!(
            "manhwa-18/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let (key, value) = raw.split_once('/').ok_or(UNSUPPORTED)?;
        let slug = value.split(['/', '?', '#']).next().ok_or(BAD)?;
        work_path(slug, "")?;
        let (name, args, authors) = match key {
            "author" | "authors" => ("authors", String::new(), true),
            "the-loai" | "translators" | "characters" | "doujinshi" => {
                (key, format!("&page={n}"), false)
            }
            _ => return Err(UNSUPPORTED.into()),
        };
        let data = route(
            &format!("{name}/{slug}"),
            &format!("routes/{name}.$slug"),
            &args,
        )?;
        return listing(&data, authors);
    }
    if matches!(mode, "popular" | "latest") {
        let order = if mode == "popular" {
            "views"
        } else {
            "updatedAt"
        };
        return listing(
            &route("danh-sach", LIST, &format!("&page={n}&sort={order}"))?,
            false,
        );
    }
    let mut args = String::from("&apply=1");
    for key in ["exclude", "include"] {
        let tags = filter_text(filters, key);
        if !tags.is_empty() {
            args.push_str(&format!("&{key}Genres={}", encode(tags)));
        }
    }
    args.push_str(&format!("&page={n}"));
    if !q.trim().is_empty() {
        args.push_str(&format!("&q={}", encode(q.trim())));
    }
    args.push_str(&format!(
        "&sort={}",
        SORT.selected(filters)?.unwrap_or("viewNumber")
    ));
    if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
        args.push_str(&format!("&status={status}"));
    }
    listing(&route("tim-kiem/nang-cao", SEARCH, &args)?, false)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = route(path, SERIES, "")?;
    let row = &data["manga"];
    let authors = row["authorNames"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let genres = row["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|slug| {
            data["genreDisplayMap"][slug]
                .as_str()
                .unwrap_or(slug)
                .to_owned()
        })
        .collect();
    let status = match row["userStatus"].as_u64() {
        Some(0) => Some("Đang tiến hành".into()),
        Some(1) => Some("Đã hoàn thành".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        status,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(row["poster"].as_str()),
        description: row["description"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = route(path, SERIES, "")?;
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        let slug = required(&row["slug"])?;
        work_path(slug, "")?;
        let mut item = chapter(path, slug, required(&row["title"])?, None)?;
        item.date_upload = row["publishedAt"].as_i64().filter(|v| *v > 0);
        chapters.push(item);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = route(&format!("{path}/{id}"), CHAPTER, "")?;
    Ok(Images::Direct(
        array(&data["chapter"]["contentUrls"])?
            .iter()
            .map(|v| image(SITE, required(v)?))
            .collect::<ResultOf<_>>()?,
    ))
}
