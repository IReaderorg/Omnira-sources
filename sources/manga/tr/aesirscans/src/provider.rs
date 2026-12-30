//! Keiyoushi src/tr/aesirscans/AesirScans.kt (Apache-2.0).
pub use crate::zeist::{details, filters, validate};
use crate::{CHAPTER, EXCLUDE, SITE, reader::*, zeist};
use omnira_source_sdk::simple::encode_query_component as encode;

const FEED: &str = "feeds/posts/default/";

fn entries(data: &Value) -> ResultOf<&[Value]> {
    let feed = data["feed"].as_object().ok_or(BAD)?;
    let Some(rows) = feed.get("entry") else {
        return Ok(&[]);
    };
    let rows = array(rows)?;
    if rows.len() > 150 {
        return Err(LIMIT.into());
    }
    Ok(rows)
}

fn tagged(row: &Value, label: &str) -> bool {
    row["category"]
        .as_array()
        .is_some_and(|tags| tags.iter().any(|v| v["term"] == label))
}

fn alternate(row: &Value) -> ResultOf<&str> {
    let mut links = array(&row["link"])?
        .iter()
        .filter(|link| link["rel"] == "alternate");
    let href = required(&links.next().ok_or(BAD)?["href"])?;
    if links.next().is_some() {
        return Err(DENIED.into());
    }
    let path = href
        .strip_prefix(SITE)
        .unwrap_or(href)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path)
}

fn post(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let data = xhr_json(&format!(
        "{SITE}/{FEED}?alt=json&path={}",
        encode(&format!("/{path}"))
    ))?;
    let [row] = entries(&data)? else {
        return Err(BAD.into());
    };
    if alternate(row)? != path {
        return Err(DENIED.into());
    }
    Ok(row.clone())
}

// This feed uses exactly one series label alongside "Chapter".
fn series_label(row: &Value) -> ResultOf<&str> {
    let mut labels = array(&row["category"])?
        .iter()
        .filter(|item| item["term"] != CHAPTER);
    let label = required(&labels.next().ok_or(DENIED)?["term"])?;
    if labels.next().is_some() || !tagged(row, CHAPTER) || label == "Series" {
        return Err(DENIED.into());
    }
    Ok(label)
}

fn label_url(category: &str, label: &str) -> ResultOf<String> {
    if label.trim().is_empty()
        || label.len() > 512
        || label.contains(['/', '\\'])
        || matches!(label, "." | "..")
        || label.chars().any(char::is_control)
    {
        return Err(DENIED.into());
    }
    Ok(format!(
        "{SITE}/{FEED}-/{category}/{}?alt=json",
        encode(label)
    ))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let Some(path) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://aesirscans.site/"))
    else {
        return zeist::catalog(mode, q, n, filters);
    };
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page);
    }
    let row = post(path.split(['?', '#']).next().ok_or(DENIED)?)?;
    let row = if tagged(&row, CHAPTER) {
        let label = series_label(&row)?;
        let data = xhr_json(&label_url("Series", label)?)?;
        let mut matches = entries(&data)?
            .iter()
            .filter(|r| tagged(r, "Series") && tagged(r, label));
        let found = matches.next().ok_or(DENIED)?;
        if matches.next().is_some() {
            return Err(DENIED.into());
        }
        found.clone()
    } else {
        row
    };
    if !EXCLUDE.iter().any(|tag| tagged(&row, tag)) {
        let mut thumb = row["media$thumbnail"]["url"].as_str().map(str::to_owned);
        if thumb.is_none()
            && let Some(html) = row["content"]["$t"].as_str()
        {
            thumb = Node::parse(html)?
                .select_first("img")?
                .and_then(|el| el.attr("src"));
        }
        page.books.push(book(
            alternate(&row)?,
            required(&row["title"]["$t"])?,
            thumb.as_deref(),
        )?);
    }
    Ok(page)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n > 4 {
        return Err(LIMIT.into());
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let raw = attr(&doc, "#chapterlist", "data-label")?
        .ok_or(BAD)?
        .replace(['\'', ','], "");
    let label = raw.trim();
    let url = label_url(CHAPTER, label)?;
    let mut start = 1;
    // Blogger can truncate a feed before the requested count.
    for current in 1..=n {
        let data = xhr_json(&format!("{url}&start-index={start}&max-results=150"))?;
        let rows = entries(&data)?;
        start += rows.len();
        let more = !rows.is_empty()
            && data["feed"]["openSearch$totalResults"]["$t"]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .is_some_and(|total| start <= total);
        if current == n || !more {
            let mut chapters = vec![];
            let mut dates = vec![];
            if current == n {
                for row in rows {
                    if series_label(row).ok() != Some(label) {
                        continue;
                    }
                    chapters.push(chapter(
                        path,
                        alternate(row)?,
                        required(&row["title"]["$t"])?,
                        None,
                    )?);
                    dates.push(
                        row["published"]["$t"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                    );
                }
            }
            upload_dates(&mut chapters, &dates);
            return Ok(Index {
                page: ChapterPage {
                    chapters,
                    has_next_page: more,
                },
                publication: Publication {
                    current_index: Some(Value::String(label.into())),
                    ..Default::default()
                },
            });
        }
    }
    Err(BAD.into())
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let row = post(id)?;
    if selection.index()?.as_str() != Some(series_label(&row)?) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(required(&row["content"]["$t"])?)?;
    let mut urls = vec![];
    for img in doc.select("img[src]")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
