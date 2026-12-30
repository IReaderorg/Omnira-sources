use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

#[derive(Default)]
pub struct Preferences;
impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![choices(
            "CHAPTER_FILTER",
            "choice",
            "章節列表顯示",
            Some("all"),
            &[
                ("all", "同時顯示卷和章節"),
                ("chapter", "僅顯示章節"),
                ("book", "僅顯示卷"),
            ],
        )]
    }
}

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("更新", "DATE_UPDATED"),
        ("本月觀看數（不能篩選類型）", "MONTH_VIEWS"),
        ("觀看數", "VIEWS"),
        ("喜愛數", "FAVORITE_COUNT"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "狀態",
    options: &[("全部", ""), ("連載", "ONGOING"), ("完結", "END")],
};
const RATING: Select<'static> = Select {
    id: "rating",
    label: "色氣程度",
    options: &[
        ("全部", ""),
        ("無", "0"),
        ("1", "1"),
        ("2", "2"),
        ("3", "3"),
        ("≥4", "4"),
        ("5", "5"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        RATING.definition(),
        FilterDef::Text {
            id: "categories".into(),
            label: "類型".into(),
        },
    ]
}

const FIELDS: &str =
    "{ id title description status imageUrl authors { id name } categories { id name } warnings }";
const CATEGORIES: &str = "allCategory { id name }";

fn graph(name: &str, query: String, variables: Value) -> ResultOf<Value> {
    let mut result = post_json(
        "api/query",
        serde_json::json!({
            "operationName":name, "query":query, "variables":variables
        }),
    )?;
    if (!result["errors"].is_null() && result["errors"].as_array().is_none_or(|v| !v.is_empty()))
        || !result["data"].is_object()
    {
        return Err(BAD.into());
    }
    Ok(result["data"].take())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

fn names(rows: &Value) -> Vec<String> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect()
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let path = format!("comic/{}", required(&row["id"])?);
    validate(&path)?;
    let mut item = book(&path, required(&row["title"])?, row["imageUrl"].as_str())?;
    let authors = names(&row["authors"]);
    item.author = (!authors.is_empty()).then(|| authors.join("，"));
    Ok(item)
}

fn common(n: u32, monthly: bool) -> ResultOf<Value> {
    let (field, sort) = if monthly {
        ("hotComics", "MONTH_VIEWS")
    } else {
        ("recentUpdate", "DATE_UPDATED")
    };
    let query = format!(
        "query commonQuery($pagination: Pagination!) {{ comics: {field}(pagination: $pagination) {FIELDS} {CATEGORIES} }}"
    );
    graph(
        "commonQuery",
        query,
        serde_json::json!({
            "categoryId":[], "pagination":{"offset":(n-1)*30, "limit":30, "orderBy":sort, "asc":false, "status":"", "sexyLevel":null}
        }),
    )
}

fn filtered(n: u32, filters: &[FilterValue]) -> ResultOf<Value> {
    let sort = SORT.selected(filters)?.unwrap_or("DATE_UPDATED");
    let status = STATUS.selected(filters)?.unwrap_or("");
    let rating = RATING.selected(filters)?.and_then(|s| s.parse::<u8>().ok());
    let keys = filter_text(filters, "categories");
    let mut categories = vec![];
    if !keys.is_empty() {
        let choices = common(1, false)?;
        for name in keys.split([',', '，']).map(str::trim) {
            let row = array(&choices["allCategory"])?
                .iter()
                .find(|v| v["id"] == name || v["name"] == name)
                .ok_or(UNSUPPORTED)?;
            categories.push(required(&row["id"])?.to_owned());
        }
    }
    let query = format!(
        "query comicByCategories($categoryId: [ID!]!, $pagination: Pagination!) {{ comics: comicByCategories(categoryId: $categoryId, pagination: $pagination) {FIELDS} {CATEGORIES} }}"
    );
    graph(
        "comicByCategories",
        query,
        serde_json::json!({
            "categoryId":categories, "pagination":{"offset":(n-1)*30, "limit":30, "orderBy":sort, "asc":false, "status":status, "sexyLevel":rating}
        }),
    )
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    // Only category and catalog queries have an offset. A keyword or
    // direct-link search has already returned its complete result.
    if n != 1 && !q.is_empty() {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let data = if let Some(raw) = [SITE, "https://komiic.cc"]
        .iter()
        .find_map(|host| q.strip_prefix(*host)?.strip_prefix("/comic/"))
    {
        let id = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        work_path(id, "")?;
        let query = format!(
            "query comicByIds($comicIds: [ID]!) {{ comics: comicByIds(comicIds: $comicIds) {FIELDS} }}"
        );
        let data = graph("comicByIds", query, serde_json::json!({"comicIds":[id]}))?;
        if array(&data["comics"])?.iter().any(|row| row["id"] != id) {
            return Err(DENIED.into());
        }
        data
    } else if !q.is_empty() {
        let query = format!(
            "query searchComicsAndAuthors($keyword: String!) {{ searchComicsAndAuthors(keyword: $keyword) {{ comics {FIELDS} }} {CATEGORIES} }}"
        );
        let mut result = graph(
            "searchComicsAndAuthors",
            query,
            serde_json::json!({"keyword":q}),
        )?;
        result["searchComicsAndAuthors"].take()
    } else if mode == "search" {
        filtered(n, filters)?
    } else {
        common(n, mode == "popular")?
    };
    let books = array(&data["comics"])?
        .iter()
        .map(item)
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        has_next_page: q.is_empty() && books.len() == 30,
        books,
    })
}

fn work(path: &str, chapters: bool) -> ResultOf<Value> {
    let id = path.strip_prefix("comic/").ok_or(DENIED)?;
    let body = if chapters {
        "comicById(comicId: $comicId) { id title } chaptersByComicId(comicId: $comicId) { id serial type size dateCreated }".to_owned()
    } else {
        format!("comicById(comicId: $comicId) {FIELDS}")
    };
    let query = format!("query mangaQuery($comicId: ID!) {{ {body} }}");
    graph("mangaQuery", query, serde_json::json!({"comicId":id}))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = work(path, false)?;
    let row = &data["comicById"];
    let card = item(row)?;
    if card.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    let mut genres = names(&row["categories"]);
    genres.extend(
        array(&row["warnings"])?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    );
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        author: card.author,
        cover_url: card.cover_url,
        genres,
        status: row["status"].as_str().map(str::to_string),
        description: row["description"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let filter = settings::get("CHAPTER_FILTER");
    let mut publication = Publication::default();
    let data = work(path, true)?;
    if let Some(parent) = data.get("comicById") {
        if parent["id"] != path.strip_prefix("comic/").ok_or(DENIED)? {
            return Err(DENIED.into());
        }
        publication.title = Some(required(&parent["title"])?.to_owned());
    }
    let mut rows = vec![];
    for row in array(&data["chaptersByComicId"])? {
        let id = required(&row["id"])?;
        work_path(id, "")?;
        let kind = required(&row["type"])?;
        if matches!(filter.as_deref(), Some("chapter" | "book")) && filter.as_deref() != Some(kind)
        {
            continue;
        }
        let serial = required(&row["serial"])?;
        let number = serial.parse::<f32>().ok().filter(|v| v.is_finite());
        let title = match kind {
            "book" => format!("第 {serial} 卷"),
            "chapter" => format!("第 {serial} 話"),
            _ => serial.to_string(),
        };
        let item = chapter(path, &format!("{path}/chapter/{id}"), &title, number)?;
        if let Some(size) = row["size"].as_u64() {
            // Upstream uses the edition label for the page count.
            publication.credit(&item, Some(&format!("{size}P")));
        }
        rows.push((
            kind,
            number,
            item,
            row["dateCreated"].as_str().unwrap_or_default().to_owned(),
        ));
    }
    rows.sort_by(|a, b| {
        b.0.cmp(a.0)
            .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    let (mut chapters, dates): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(_, _, item, date)| (item, date))
        .unzip();
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let number = id.strip_prefix(&format!("{path}/chapter/")).ok_or(DENIED)?;
    let query = "query imagesByChapterId($chapterId: ID!) { imagesByChapterId(chapterId: $chapterId) { kid } }";
    let data = graph(
        "imagesByChapterId",
        query.into(),
        serde_json::json!({"chapterId":number}),
    )?;
    let mut urls = vec![];
    for row in array(&data["imagesByChapterId"])? {
        let key = required(&row["kid"])?;
        work_path(key, "")?;
        urls.push(format!("{SITE}/api/image/{key}"));
    }
    Ok(Images::Direct(urls))
}
