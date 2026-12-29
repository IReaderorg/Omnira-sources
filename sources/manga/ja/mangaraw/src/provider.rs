use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "並び順",
    options: &[
        ("月間人気", "views_month"),
        ("週間人気", "views_week"),
        ("日間人気", "views_day"),
        ("最新更新", "latest"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
}

const API: &str = "https://api.mangarw.com/api/v1";

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let id = decimal(raw.split(['/', '?', '#']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(&format!("manga/{id}"))?));
    }
    let url = if !q.is_empty() {
        format!("{API}/search/?keyword={}", encode(q))
    } else {
        let sort = match mode {
            "popular" => "views_month",
            "latest" => "latest",
            _ => SORT.selected(filters)?.unwrap_or("views_month"),
        };
        format!("{API}/browse/?page={n}&limit=24&sort={sort}")
    };
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["data"])? {
        let id = row["id"].as_u64().ok_or(BAD)?;
        books.push(book(
            &format!("manga/{id}"),
            required(&row["title"])?,
            row["image"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: q.is_empty() && data["pagination"]["hasMore"] == true,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let response = xhr_json(&format!("{API}/{path}"))?;
    let row = &response["data"];
    if format!("manga/{}", row["id"].as_u64().ok_or(BAD)?) != path {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    for key in ["genres", "tags"] {
        if row[key].is_null() {
            continue;
        }
        for value in array(&row[key])? {
            let label = required(&value["name"])?.to_owned();
            if !genres.contains(&label) {
                genres.push(label);
            }
        }
    }
    let text = ["description", "alternative"]
        .into_iter()
        .filter_map(|k| row[k].as_str())
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: None,
        status: row["status"].as_str().map(str::to_owned),
        genres,
        description: (!text.is_empty()).then_some(text),
        cover_url: cover(row["image"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{API}/{path}/chapters?order=desc"))?;
        for row in array(&data["data"])? {
            let id = row["id"].as_u64().ok_or(BAD)?.to_string();
            chapters.push(chapter(
                path,
                &id,
                required(&row["title"])?,
                row["index"].as_f64().map(|x| x as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    decimal(id)?;
    let response = xhr_json(&format!("{API}/chapter/{id}"))?;
    let data = &response["data"];
    let storage = required(&data["storageUrl"])?;
    let mut urls = vec![];
    for block in array(&data["content"])? {
        let body = &block["data"];
        match required(&block["type"])? {
            "selfhosted" => {
                let from = body["from"].as_u64().ok_or(BAD)?;
                let to = body["to"].as_u64().ok_or(BAD)?;
                let pattern = required(&body["url"])?;
                if from > to || to - from >= 1024 || pattern.len() > 4096 || storage.len() > 4096 {
                    return Err(LIMIT.into());
                }
                for i in from..=to {
                    let url = format!("{storage}{}", pattern.replace("{page}", &i.to_string()));
                    origin(&url)?;
                    urls.push(url);
                }
            }
            kind @ ("hotlink" | "external") => {
                let prefix = if kind == "external" { storage } else { "" };
                for item in array(body)? {
                    if urls.len() >= 1024 || prefix.len() > 4096 {
                        return Err(LIMIT.into());
                    }
                    let url = format!("{prefix}{}", required(item)?);
                    origin(&url)?;
                    urls.push(url);
                }
            }
            _ => return Err(UNSUPPORTED.into()),
        }
        if urls.len() > 1024 {
            return Err(LIMIT.into());
        }
    }
    Ok(Images::Direct(urls))
}
