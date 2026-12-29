use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort By",
    options: &[
        ("All", ""),
        ("新着順", "last_episode_published_at"),
        ("閲覧数順", "total_view_count"),
        ("スキ！数順", "loves_count"),
        ("担当希望数順", "editor_requests_count"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "taxonomy".into(),
            label: "Tag / Genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comics/")
}

fn taxonomy(name: &str) -> ResultOf<String> {
    for (route, key) in [("official_tags", "tag"), ("comic_genres", "genre")] {
        let data = xhr_json(&format!("{SITE}/api/{route}.json"))?;
        if array(&data["data"])?
            .iter()
            .any(|row| row["attributes"]["name"] == name)
        {
            return Ok(format!("{key}={}", encode(name)));
        }
    }
    Err(UNSUPPORTED.into())
}

fn relation<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item["relationships"][key]["data"]["id"].as_str()
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let route = match mode {
        "popular" => format!("comics/search.json?sort=weekly_view_count&page={n}&size=20"),
        "latest" => format!("episodes/latest.json?page={n}&size=20"),
        _ => {
            let mut args = vec![];
            if !q.is_empty() {
                args.push(format!("keywords={}", encode(q)));
            }
            args.push(format!("size=20&page={n}"));
            if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
                args.push(format!("sort={sort}"));
            }
            let name = filter_text(filters, "taxonomy");
            if !name.is_empty() {
                args.push(taxonomy(name)?);
            }
            format!("comics/search.json?{}", args.join("&"))
        }
    };
    let response = xhr_json(&format!("{SITE}/api/{route}"))?;
    let mut by_id = std::collections::BTreeMap::new();
    for item in array(&response["included"])? {
        by_id.insert(required(&item["id"])?, item);
    }
    let data = &response["data"];
    let refs = &data["relationships"];
    let rows = if refs["comics"].is_null() {
        &refs["episodes"]
    } else {
        &refs["comics"]
    };
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for row in array(&rows["data"])? {
        let item = *by_id.get(required(&row["id"])?).ok_or(BAD)?;
        let comic = match relation(item, "comic") {
            Some(id) => *by_id.get(id).ok_or(BAD)?,
            None => item,
        };
        let attrs = &comic["attributes"];
        let path = format!("comics/{}", required(&attrs["dir_name"])?);
        validate(&path)?;
        let src = relation(item, "thumbnail_image")
            .and_then(|id| by_id.get(id))
            .and_then(|v| v["attributes"]["url"].as_str());
        if seen.insert(path.clone()) {
            books.push(book(&path, required(&attrs["title"])?, src)?);
        }
    }
    let page = &data["attributes"];
    let more =
        page["current_page"].as_u64().ok_or(BAD)? < page["total_page"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let response = xhr_json(&format!("{SITE}/api/{path}.json"))?;
    let data = &response["data"];
    let attrs = &data["attributes"];
    let mut authors = vec![];
    if !attrs["authors"].is_null() {
        for name in array(&attrs["authors"])? {
            authors.push(required(name)?);
        }
    }
    let mut genres = vec![];
    let mut cover_url = None;
    for item in array(&response["included"])? {
        let id = Some(required(&item["id"])?);
        if item["type"] == "image" && id == relation(data, "thumbnail_image") {
            cover_url = cover(item["attributes"]["url"].as_str());
        }
        if item["type"] == "comic_genre" && id == relation(data, "comic_genre") {
            genres.push(required(&item["attributes"]["name"])?.to_owned());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&attrs["title"])?.into(),
        genres,
        cover_url,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: attrs["outline"].as_str().map(str::to_owned),
        status: Some(
            if attrs["finished"] == true {
                "Completed"
            } else {
                "Ongoing"
            }
            .into(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let response = xhr_json(&format!("{SITE}/api/{path}/episodes.json"))?;
        for item in array(&response["data"])?.iter().rev() {
            let attrs = &item["attributes"];
            let key = required(&attrs["key"])?;
            work_path(key, "")?;
            let order = attrs["sort_volume"].as_u64().ok_or(BAD)?;
            let mut name = format!("Chapter {}", required(&attrs["volume"])?);
            if let Some(title) = attrs["title"].as_str().filter(|s| !s.is_empty()) {
                name.push_str(&format!(" - {title}"));
            }
            chapters.push(chapter(
                path,
                &format!("{key}/{order}"),
                &name,
                Some(order as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (_, order) = id.split_once('/').ok_or(DENIED)?;
    let response = xhr_json(&format!(
        "{SITE}/api/{path}/episodes/{}/viewer.json",
        decimal(order)?
    ))?;
    let mut pages = std::collections::BTreeMap::new();
    for row in array(&response["episode_pages"])? {
        let n = row["order_index"].as_u64().ok_or(BAD)?;
        let url = image(SITE, required(&row["image"]["original_url"])?)?;
        if pages.insert(n, url).is_some() {
            return Err(BAD.into());
        }
    }
    Ok(Images::Direct(pages.into_values().collect()))
}
