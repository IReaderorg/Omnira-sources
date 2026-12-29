use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const ORDER: Select<'static> = Select {
    id: "order",
    label: "排序",
    options: &[("降序", "desc"), ("升序", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        ORDER.definition(),
        FilterDef::Text {
            id: "orderBy".into(),
            label: "排序字段".into(),
        },
        FilterDef::Text {
            id: "theme".into(),
            label: "题材".into(),
        },
        FilterDef::Text {
            id: "grade".into(),
            label: "级别".into(),
        },
        FilterDef::Text {
            id: "updateStatus".into(),
            label: "状态".into(),
        },
    ]
}

fn number(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix("manga/detail/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    number(path).map(|_| ())
}

fn thumbnail(row: &Value) -> Option<String> {
    let src = row["cover"].as_str()?.strip_prefix('/')?;
    cover(Some(&format!("/api/{src}")))
}

fn category(input: &str, id: &str, tree: &Value) -> ResultOf<Value> {
    if input.is_empty() {
        return Ok(if id == "orderBy" {
            Value::from("views")
        } else {
            Value::Null
        });
    }
    let field = array(&tree["data"])?
        .iter()
        .find(|r| r["key"] == id)
        .ok_or(UNSUPPORTED)?;
    let option = array(&field["value"])?
        .iter()
        .find(|v| v["label"] == input || v["value"] == input)
        .ok_or(UNSUPPORTED)?;
    let value = required(&option["value"])?;
    Ok(if value == "all" {
        Value::Null
    } else {
        Value::from(value)
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/manga/detail/")) {
        let path = local_path(q)?;
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let mut body = serde_json::json!({
        "pageNum":n, "pageSize":24, "keyword":(!q.is_empty()).then_some(q),
        "orderBy":if mode == "latest" { "updateTime" } else { "views" }, "order":"desc",
        "theme":null, "grade":null, "updateStatus":null
    });
    if mode == "search" {
        body["order"] = Value::from(ORDER.selected(filters)?.unwrap_or("desc"));
        if filters
            .iter()
            .any(|f| f.id != "order" && !f.value.trim().is_empty())
        {
            let tree = xhr_json(&format!("{SITE}/api/manga/common/categoryTree"))?;
            for id in ["theme", "grade", "updateStatus", "orderBy"] {
                body[id] = category(filter_text(filters, id), id, &tree)?;
            }
        }
    }
    let result = post_json("api/manga/common/list", body)?;
    let data = &result["data"];
    let mut books = vec![];
    for row in array(&data["records"])? {
        let path = format!("manga/detail/{}", row["id"].as_u64().ok_or(BAD)?);
        validate(&path)?;
        let mut item = book(&path, required(&row["title"])?, thumbnail(row).as_deref())?;
        item.author = row["author"].as_str().map(str::to_string);
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page: data["current"].as_u64().ok_or(BAD)? < data["pages"].as_u64().ok_or(BAD)?,
    })
}

fn get(path: &str) -> ResultOf<Value> {
    let id = number(path)?;
    let mut result = xhr_json(&format!("{SITE}/api/manga/common/get?id={id}"))?;
    if result["data"]["id"].as_u64().ok_or(BAD)?.to_string() != id {
        return Err(DENIED.into());
    }
    Ok(result["data"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = get(path)?;
    let status = match row["updateStatus"].as_str() {
        Some("0") => Some("连载中".into()),
        Some("1") => Some("已完结".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: thumbnail(&row),
        author: row["author"].as_str().map(str::to_string),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        description: row["description"].as_str().map(str::to_string),
        status,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut dates = vec![];
    let row = get(path)?;
    let mut chapters = vec![];
    if !row["chapters"].is_null() {
        for part in array(&row["chapters"])?.iter().rev() {
            let id = part["id"].as_u64().ok_or(BAD)?.to_string();
            dates.push(part["updateTime"].as_str().unwrap_or_default().to_owned());
            chapters.push(chapter(
                path,
                decimal(&id)?,
                required(&part["title"])?,
                None,
            )?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication::titled(required(&row["title"])?),
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let response = xhr_json(&format!(
        "{SITE}/api/manga/common/getChapterList?chapterId={}",
        decimal(id)?
    ))?;
    let mut urls = vec![];
    for file in array(&response["data"]["chapters"])? {
        let raw = required(&file["url"])?;
        let path = raw.split('?').next().ok_or(BAD)?;
        if !path.starts_with('/') || path.starts_with("//") || local_path(path)?.is_empty() {
            return Err(DENIED.into());
        }
        let url = format!("{SITE}/api{raw}");
        origin(&url)?;
        urls.push(url);
    }
    Ok(Images::Temporary(urls))
}
