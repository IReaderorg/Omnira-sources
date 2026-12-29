//! Apache-2.0, Keiyoushi src/ar/mangatime, 79b9d048914d.
use crate::{SITE, reader::*, shared::*};
use serde_json::json as object;

inputs!(clean, times, parameter, string, scalar, list);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}
fn parts(path: &str) -> ResultOf<(&str, &str)> {
    let (kind, rest) = path.split_once('/').ok_or(BAD)?;
    let (slug, id) = rest.split_once('/').ok_or(BAD)?;
    clean(kind)?;
    Ok((clean(slug)?, clean(id)?))
}
pub fn validate(path: &str) -> ResultOf<()> {
    parts(path).map(|_| ())
}
fn query(method: &str, arg: Value) -> ResultOf<Value> {
    let mut url = format!("{SITE}/api/trpc/{method}?batch=1");
    parameter(&mut url, "input", &object!({"0":{"json":arg}}).to_string());
    let mut result = xhr_json(&url)?;
    result
        .pointer_mut("/0/result/data/json")
        .map(Value::take)
        .ok_or_else(|| BAD.into())
}
fn art(row: &Value) -> Option<String> {
    string(&row["coverUrl"]).map(|v| v.replace(' ', "%20"))
}
pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let sort = if mode == "latest" {
        "recent"
    } else {
        "popularity"
    };
    let mut args = object!({"page":n,"limit":24,"sortBy":sort,"sortOrder":"desc"});
    if mode == "search" {
        args["query"] = Value::String(q.into());
    }
    let data = query("search.searchSeries", args)?;
    let mut books = vec![];
    for item in array(&data["results"])? {
        let key = format!(
            "{}/{}/{}",
            required(&item["type"])?,
            required(&item["slug"])?,
            required(&item["id"])?
        );
        validate(&key)?;
        books.push(book(&key, required(&item["title"])?, art(item).as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["hasMore"] == true,
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = query("content.getSeriesBySlug", object!({"slug":parts(path)?.0}))?;
    let mut genres = list(&row["genres"], "name");
    genres.extend(string(&row["type"]));
    let genres = genres
        .iter()
        .flat_map(|s| s.split(['،', ',']))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: scalar(&row["title"])?,
        author: None,
        status: string(&row["status"]),
        description: string(&row["description"]),
        genres,
        cover_url: cover(art(&row).as_deref()),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let data = query(
        "content.getChapters",
        object!({"seriesId":parts(path)?.1,"limit":-1}),
    )?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])?.iter().rev() {
        let number = scalar(&row["number"])?;
        if row["isUnlocked"] == false || number.parse::<u32>().is_err() {
            continue;
        }
        let mut title = format!("الفصل {number}");
        if let Some(text) = string(&row["title"]) {
            title.push_str(&format!(" - {text}"));
        }
        chapters.push(chapter(path, &number, &title, number.parse().ok())?);
        dates.push(string(&row["publishedAt"]).unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (slug, series) = parts(path)?;
    let number = id.parse::<u32>().map_err(|_| BAD)?;
    let data = query(
        "content.getChapterPages",
        object!({"seriesSlug":slug,"chapterNumber":number}),
    )?;
    if data["isUnlocked"] != true || data["seriesId"] != series {
        return Err(DENIED.into());
    }
    direct(
        array(&data["pages"])?
            .iter()
            .map(|v| image(SITE, &required(v)?.replace(' ', "%20")))
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
