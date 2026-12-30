//! Keiyoushi Hiper.kt and Dto.kt. Hipertoon's anonymous request only.
//! No replayed WebView headers, cookie bootstrap or access retries.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;
use serde_json::json;
use std::collections::BTreeMap;

const SORT: &[(&str, &str)] = &[
    ("Relevância", "relevance"),
    ("Popular", "popular"),
    ("Nota", "score"),
    ("Recentes", "recent"),
    ("Novos", "newest"),
    ("Antigos", "oldest"),
    ("A-Z", "alphabetical"),
];
const TYPES: &[(&str, &str)] = &[
    ("Todos", ""),
    ("Manga", "manga"),
    ("Manhwa", "manhwa"),
    ("Manhua", "manhua"),
    ("Webtoon", "webtoon"),
    ("One Shot", "one_shot"),
];
const STATUS: &[(&str, &str)] = &[
    ("Todos", ""),
    ("Em andamento", "ongoing"),
    ("Completo", "completed"),
    ("Hiato", "hiatus"),
    ("Cancelado", "cancelled"),
];

pub fn filters() -> Vec<FilterDef> {
    [
        ("sort", "Ordenar", SORT),
        ("type", "Tipo", TYPES),
        ("status", "Status", STATUS),
    ]
    .into_iter()
    .map(|(id, label, values)| FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: values.iter().map(|(s, _)| s.to_string()).collect(),
    })
    .chain([FilterDef::Text {
        id: "genre".into(),
        label: "Gênero".into(),
    }])
    .collect()
}

fn call(method: &str, input: Value) -> ResultOf<Value> {
    let data = encode_query_component(&json!({"json":input}).to_string());
    let mut message = xhr_json(&format!("{SITE}/api/trpc/{method}?input={data}"))?;
    if !message["error"].is_null() {
        return Err(DENIED.into());
    }
    message
        .pointer_mut("/result/data/json")
        .map(Value::take)
        .ok_or_else(|| BAD.into())
}

fn slug(path: &str) -> ResultOf<&str> {
    let id = path.strip_prefix("manga/").ok_or(DENIED)?;
    if id.is_empty()
        || id.len() > 200
        || !id.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    slug(path).map(|_| ())
}

fn locked(row: &Value) -> bool {
    ["isLocked", "isPremium", "loginRequired"]
        .iter()
        .any(|k| !matches!(row.get(*k), None | Some(Value::Bool(false))))
}

fn eligible(row: &Value) -> bool {
    !locked(row)
        && row["contentRating"] == "safe"
        && matches!(
            row["type"].as_str(),
            Some("manga" | "manhwa" | "manhua" | "webtoon" | "one_shot")
        )
}

pub fn catalog(mode: &str, q: &str, n: u32, params: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let choice = |id: &str, options: &'static [(&'static str, &'static str)]| {
        options
            .iter()
            .find(|(label, _)| *label == filter_text(params, id))
            .map(|(_, v)| *v)
    };
    let sort = match mode {
        "popular" => "popular",
        "latest" => "recent",
        _ => choice("sort", SORT).unwrap_or("relevance"),
    };
    let mut facets = json!({});
    for (key, options) in [("status", STATUS), ("type", TYPES)] {
        if let Some(v) = choice(key, options).filter(|v| !v.is_empty()) {
            facets[key] = json!(v);
        }
    }
    let genre = filter_text(params, "genre");
    if !genre.is_empty() {
        facets["genres"] = json!([genre]);
    }
    let data = call(
        "search.query",
        json!({
            "q":q,"sort":sort,"filters":facets,"limit":30,"offset":(n-1)*30,"maxRating":"safe"
        }),
    )?;
    let hits = array(&data["hits"])?;
    let mut books = Vec::new();
    for row in hits.iter().filter(|row| eligible(row)) {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["coverUrl"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: !hits.is_empty(),
    })
}

fn work(path: &str) -> ResultOf<Value> {
    let id = slug(path)?;
    let row = call("series.bySlugWithGenres", json!({"slug":id}))?;
    if row["slug"] != id || !eligible(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = work(path)?;
    let strings = |key: &str| -> ResultOf<Vec<String>> {
        if row[key].is_null() {
            return Ok(vec![]);
        }
        array(&row[key])?
            .iter()
            .map(|v| required(v).map(str::to_string))
            .collect()
    };
    let authors = strings("authors")?;
    let mut genres = strings("genres")?;
    genres.push(required(&row["type"])?.into());
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.to_owned(),
        cover_url: cover(row["coverUrl"].as_str()),
        description: row["synopsis"].as_str().map(str::to_string),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        genres,
        status: row["status"].as_str().map(str::to_string),
    })
}

fn chapter_title(row: &Value, number: f64) -> String {
    let title = row["title"].as_str().unwrap_or_default().trim();
    if title.is_empty() {
        format!("Chapter {number}")
    } else if title
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|s| s.parse::<f64>().ok() == Some(number))
    {
        title.into()
    } else {
        format!("Chapter {number} {title}")
    }
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let row = work(path)?;
    let series = row["id"].as_u64().ok_or(BAD)?;
    let rows = call("series.chapters", json!({"seriesId":series}))?;
    let mut dates = vec![];
    for item in array(&rows)? {
        if locked(item) {
            continue;
        }
        let number = item["number"].as_f64().ok_or(BAD)?;
        let id = item["id"].as_u64().ok_or(BAD)?.to_string();
        // Numbers can repeat or move. Keep the provider ID in the saved key
        // and take the number only from the same fresh index as that ID.
        page.chapters.push(chapter(
            path,
            &id,
            &chapter_title(item, number),
            Some(number as f32),
        )?);
        dates.push(item["createdAt"].as_str().unwrap_or_default().to_string());
    }
    upload_dates(&mut page.chapters, &dates);
    let mut publication = Publication::titled(required(&row["title"])?);
    publication.current_index = Some(rows);
    Ok(Index { page, publication })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let uid = id.parse::<u64>().map_err(|_| DENIED)?;
    let entry = array(selection.index()?)?
        .iter()
        .find(|v| v["id"].as_u64() == Some(uid) && !locked(v))
        .ok_or(DENIED)?;
    let number = entry["number"].as_f64().ok_or(BAD)?;
    let result = call(
        "reader.chapterPages",
        json!({
            "seriesSlug":slug(selection)?,"chapterNumber":number,"chapterId":uid
        }),
    )?;
    let rows = array(&result)?;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(DENIED.into());
    }
    let mut pages = BTreeMap::new();
    for row in rows {
        let i = row["pageOrder"].as_u64().ok_or(BAD)?;
        let url = if row["avifUrl"].is_null() {
            &row["webpUrl"]
        } else {
            &row["avifUrl"]
        };
        if locked(row) || pages.insert(i, image(SITE, required(url)?)?).is_some() {
            return Err(DENIED.into());
        }
    }
    Ok(Images::Direct(pages.into_values().collect()))
}
