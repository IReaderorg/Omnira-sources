use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn key(path: &str) -> ResultOf<&str> {
    let (_, id) = path.rsplit_once('-').ok_or(DENIED)?;
    decimal(id)?;
    Ok(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "detay/")?;
    key(path).map(|_| ())
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let id = row["apiId"]
        .as_u64()
        .or_else(|| row["id"].as_u64())
        .ok_or(BAD)?;
    let path = format!("detay/{}-{id}", required(&row["slug"])?);
    validate(&path)?;
    let mut title = required(&row["title"])?;
    if row["displayTitle"] == "TURKISH"
        && let Ok(local) = required(&row["titleTr"])
    {
        title = local;
    }
    book(&path, title, row["coverImage"].as_str())
}

fn manga() -> ResultOf<Vec<Value>> {
    let data = json(&format!("{SITE}/api/series"))?;
    Ok(array(&data)?
        .iter()
        .filter(|v| v["type"] == "MANGA")
        .cloned()
        .collect())
}

pub fn catalog(mode: &str, q: &str, _: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut list = manga()?;
    let mut books = vec![];
    if mode == "popular" {
        list.sort_by_key(|r| std::cmp::Reverse(r["viewCount"].as_u64().unwrap_or_default()));
    }
    let query = q.trim().to_lowercase();
    let link = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.faichisubs.com/"))
        .and_then(|s| s.strip_prefix("detay/").or_else(|| s.strip_prefix("oku/")))
        .and_then(|s| s.split(['/', '?', '#']).next())
        .and_then(|s| s.rsplit('-').next());
    for row in list {
        if let Some(id) = link {
            let item = card(&row)?;
            if key(&item.key)? == id {
                books.push(item);
            }
        } else if query.is_empty()
            || [row["title"].as_str(), row["titleTr"].as_str()]
                .into_iter()
                .flatten()
                .chain(
                    row["synonyms"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                )
                .any(|s| s.to_lowercase().contains(&query))
        {
            books.push(card(&row)?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn episode(path: &str, id: &str) -> ResultOf<Value> {
    let data = json(&format!("{SITE}/api/manga/{}/{id}", key(path)?))?;
    let series = &data["series"];
    if series.get("type").is_some_and(|t| t != "MANGA")
        || card(series)?.key != format!("{SITE}/{path}")
    {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn series(path: &str) -> ResultOf<(Value, Option<Value>)> {
    let row = manga()?
        .into_iter()
        .find(|r| card(r).is_ok_and(|item| item.key == format!("{SITE}/{path}")))
        .ok_or(DENIED)?;
    let Some(first) = row["episodes"].as_array().and_then(|v| v.first()) else {
        return Ok((row, None));
    };
    let number = first["episodeNum"].as_f64().ok_or(BAD)?;
    let mut data = episode(path, &number.to_string())?;
    // The first episode is also the index. Its page list belongs only to
    // that episode and this lookup, even if the order changes later.
    let index = data["series"].take();
    Ok((
        index,
        Some(serde_json::json!({"id":number.to_string(), "pages":data["mangaPages"].take()})),
    ))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (v, _) = series(path)?;
    let item = card(&v)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description: v["description"].as_str().map(str::to_owned),
        status: v["status"].as_str().map(str::to_owned),
        genres: v["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let (data, current_index) = series(path)?;
    if data["episodes"].is_null() {
        return Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        }
        .into());
    }
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["episodes"])? {
        let number = row["episodeNum"].as_f64().ok_or(BAD)?;
        let title = row["title"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Bölüm {number}"));
        dates.push(row["createdAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(
            path,
            &number.to_string(),
            &title,
            Some(number as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    chapters.reverse();
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication {
            title: Some(card(&data)?.title),
            current_index,
            ..Publication::default()
        },
    })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let snapshot = selection.index()?;
    let other;
    let items = if snapshot["id"] == id {
        &snapshot["pages"]
    } else {
        other = episode(selection, id)?;
        if !array(&other["series"]["episodes"])?.iter().any(|row| {
            row["episodeNum"]
                .as_f64()
                .is_some_and(|n| n.to_string() == id)
        }) {
            return Err(DENIED.into());
        }
        &other["mangaPages"]
    };
    let mut pages = vec![];
    for row in array(items)? {
        pages.push((
            row["pageOrder"].as_i64().ok_or(BAD)?,
            image(SITE, required(&row["imageUrl"])?)?,
        ));
    }
    pages.sort_by_key(|(n, _)| *n);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, src)| src).collect(),
    ))
}
