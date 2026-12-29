use crate::{SITE, reader::*};

const ENTRIES_QUERY: &str = r"
query ($inputs: InputEntries) {
        entries(inputs: $inputs) {
            docs {
                title
                title_normalized
                thumbnail
            }
            totalPages
        }
    }
";

const ENTRY_QUERY: &str = r"
query ($inputs: InputEntries) {
        entry(inputs: $inputs) {
            title
            title_normalized
            thumbnail
            description
            status
            modified_date
            authors { name }
            genres { name }
            entries_setting { premium }
            entries_data {
                volume_name
                chapters {
                    name
                    index
                }
            }
        }
    }
";

const PAGES_QUERY: &str = r"
query ($inputs: InputEntries) {
        entry(inputs: $inputs) {
            title
            title_normalized
            entries_data {
                volume_name
                chapters {
                    name
                    index
                    images
                }
            }
        }
    }
";

const GENRES_QUERY: &str = r"
query ($limit: Int) {
        genres(limit: $limit) {
            name
            uid
        }
    }
";

const CDN: &str = "https://img.rehanman.com/uploads/data/china18sky";

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "分类".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "webtoon/")
}

fn graph(query: &str, variables: Value) -> ResultOf<Value> {
    let payload = serde_json::json!({ "query": query, "variables": variables });
    let mut response = api_query("https://api.rehanman.com/manga-graphql", payload, None)?;
    if !response["errors"].is_null() || !response["data"].is_object() {
        return Err(BAD.into());
    }
    Ok(response["data"].take())
}

fn picture(name: &str) -> ResultOf<String> {
    if name.starts_with('/') || name.contains(':') {
        return Err(DENIED.into());
    }
    image(CDN, name)
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let path = format!("webtoon/{}", required(&row["title_normalized"])?);
    validate(&path)?;
    let src = row["thumbnail"].as_str().map(picture).transpose()?;
    book(&path, required(&row["title"])?, src.as_deref())
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q.strip_prefix(&format!("{SITE}/webtoon/")) {
        let path = format!("webtoon/{}", link.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let name = filter_text(filters, "genre");
    let mut inputs =
        serde_json::json!({"page":n, "limit":30, "adult":true, "is_hide":false, "type":"new"});
    if !q.is_empty() {
        inputs["type"] = "search".into();
        inputs["key"] = q.into();
    } else if !name.is_empty() {
        let list = graph(GENRES_QUERY, serde_json::json!({"limit":100}))?;
        let tag = array(&list["genres"])?
            .iter()
            .find(|v| v["name"] == name || v["uid"] == name)
            .ok_or(UNSUPPORTED)?;
        let uid = required(&tag["uid"])?;
        inputs["type"] = "genres".into();
        inputs["genre"] = uid.into();
        inputs["genres"] = serde_json::json!([uid]);
    }
    let response = graph(ENTRIES_QUERY, serde_json::json!({"inputs":inputs}))?;
    let data = &response["entries"];
    let books = array(&data["docs"])?
        .iter()
        .map(item)
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) < data["totalPages"].as_u64().ok_or(BAD)?,
    })
}

fn entry(path: &str, query: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("webtoon/").ok_or(DENIED)?;
    let mut data = graph(
        query,
        serde_json::json!({"inputs":{"title_normalized":slug}}),
    )?;
    if data["entry"]["title_normalized"] != slug {
        return Err(DENIED.into());
    }
    Ok(data["entry"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = entry(path, ENTRY_QUERY)?;
    let card = item(&row)?;
    let names = |key: &str| {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(str::to_string))
            .collect::<Vec<_>>()
    };
    let authors = names("authors");
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        cover_url: card.cover_url,
        genres: names("genres"),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: row["description"].as_str().map(str::to_string),
        status: row["status"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let row = entry(path, ENTRY_QUERY)?;
    // The existing images query returns the entire volume, even when a user
    // selects an individual chapter. Do not issue it for a premium volume.
    if array(&row["entries_setting"])?
        .iter()
        .any(|v| v["premium"] != false)
    {
        return Err(DENIED.into());
    }
    let data = &row["entries_data"];
    let volume = required(&data["volume_name"])?;
    work_path(volume, "")?;
    let mut chapters = vec![];
    for part in array(&data["chapters"])?.iter().rev() {
        let num = part["index"]
            .as_u64()
            .ok_or(BAD)?
            .checked_add(1)
            .ok_or(BAD)?;
        chapters.push(chapter(
            path,
            &format!("{volume}/ch-{num}"),
            required(&part["name"])?,
            Some(num as f32),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (volume, raw) = id.split_once("/ch-").ok_or(DENIED)?;
    let index = raw
        .parse::<u64>()
        .map_err(|_| BAD)?
        .checked_sub(1)
        .ok_or(BAD)?;
    let row = entry(path, PAGES_QUERY)?;
    let data = &row["entries_data"];
    if data["volume_name"] != volume {
        return Err(DENIED.into());
    }
    let part = array(&data["chapters"])?
        .iter()
        .find(|v| v["index"].as_u64() == Some(index))
        .ok_or(BAD)?;
    let mut urls = vec![];
    for value in array(&part["images"])? {
        urls.push(picture(required(value)?)?);
    }
    Ok(Images::Direct(urls))
}
