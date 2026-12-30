//! Apache-2.0, Keiyoushi src/ar/mangaorigin at 79b9d048914d.
use crate::{SITE, reader::*, shared::*};
use omnira_source_sdk::simple::encode_query_component as encode;

inputs!(
    public,
    public_link,
    at,
    link_text,
    detail_line,
    select,
    complete_index,
    times,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);

const READER: &str = "https://mangaoriginread.blogspot.com";
pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("genre", "التصنيف")])
}
pub fn validate(path: &str) -> ResultOf<()> {
    let mut parts = path.split('/');
    let year = parts.next().ok_or(BAD)?;
    let month = parts.next().ok_or(BAD)?;
    if parts.next().is_none()
        || parts.next().is_some()
        || year.len() != 4
        || month.len() != 2
        || !path.ends_with(".html")
        || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    decimal(year)?;
    decimal(month)?;
    Ok(())
}
fn entries(data: &Value) -> ResultOf<&[Value]> {
    // Blogger omits entry for an empty feed. A missing feed or non-array
    // entry must not look like a successful empty catalog refresh.
    Ok(data["feed"]
        .as_object()
        .ok_or(BAD)?
        .get("entry")
        .map(array)
        .transpose()?
        .unwrap_or_default())
}
fn post(base: &str, path: &str, projection: &str) -> ResultOf<Value> {
    validate(path)?;
    let data = xhr_json(&format!(
        "{base}/feeds/posts/{projection}?alt=json&path=/{path}"
    ))?;
    match entries(&data)? {
        [] => Err("source.removed".into()),
        [row] if path_of(row, base)? == path => Ok(row.clone()),
        [_] => Err(DENIED.into()),
        _ => Err(BAD.into()),
    }
}
fn path_of(entry: &Value, base: &str) -> ResultOf<String> {
    let item = array(&entry["link"])?
        .iter()
        .find(|link| link["rel"] == "alternate")
        .ok_or(BAD)?;
    let url = required(&item["href"])?;
    let path = url
        .strip_prefix(base)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path.into())
}
fn original(value: &str) -> String {
    let size = |s: &str| {
        s.starts_with(['s', 'w', 'h']) && s.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
    };
    if let Some((base, suffix)) = value.rsplit_once('=')
        && size(suffix)
        && !suffix.contains('/')
    {
        return format!("{base}=s0");
    }
    if let Some((dir, file)) = value.rsplit_once('/')
        && let Some((base, segment)) = dir.rsplit_once('/')
        && size(segment)
    {
        return format!("{base}/s0/{file}");
    }
    value.into()
}
fn fields(entry: &Value) -> ResultOf<(String, Option<String>)> {
    let title = required(&entry["title"]["$t"])?
        .strip_suffix("- القصة")
        .ok_or(BAD)?
        .trim();
    let art = entry["media$thumbnail"]["url"].as_str().map(original);
    Ok((title.into(), art))
}
fn label(row: &Value) -> Option<String> {
    list(&row["category"], "term")
        .into_iter()
        .find(|t| !t.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c)))
}
pub fn catalog(_: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        return linked_series(q);
    }
    let genre = filter_text(f, "genre");
    let mut terms = "\"جميع الفصول\"".to_string();
    if !genre.is_empty() {
        terms.push_str(&format!(" label:\"{genre}\""));
    }
    if !q.trim().is_empty() {
        terms.push_str(&format!(" {}", q.trim()));
    }
    let mut url = format!("{SITE}/feeds/posts/summary?alt=json");
    parameter(&mut url, "q", &terms);
    let data = xhr_json(&format!(
        "{url}&start-index={}&max-results=26",
        u64::from(n - 1) * 25 + 1
    ))?;
    let rows = entries(&data)?;
    let mut books = vec![];
    for item in rows.iter().take(25) {
        let Ok((title, cover)) = fields(item) else {
            continue;
        };
        books.push(book(&path_of(item, SITE)?, &title, cover.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: rows.len() > 25,
    })
}
fn linked_series(input: &str) -> ResultOf<BookPage> {
    let path = public_link(input, &["mangaoriginread.blogspot.com"])?
        .split('?')
        .next()
        .ok_or(BAD)?;
    let series = if let Some(name) = path.strip_prefix("search/label/") {
        link_text(name)?
    } else {
        let entry = match post(SITE, path, "default") {
            Err(code) if code == "source.removed" && input.starts_with(&format!("{READER}/")) => {
                post(READER, path, "summary")?
            }
            other => other?,
        };
        if fields(&entry).is_ok() {
            return Ok(one_book(details(&path_of(&entry, SITE)?)?));
        }
        label(&entry).ok_or(BAD)?
    };
    if series.contains('"') || series.len() > 384 {
        return Err(BAD.into());
    }
    // The reader and team blogs sometimes spell the same label differently.
    // Only a unique team post can establish a work identity.
    let path = match series_match(&series, true)? {
        Some(found) => found,
        None => series_match(&series, false)?.ok_or(BAD)?,
    };
    Ok(one_book(details(&path)?))
}

fn series_match(series: &str, exact: bool) -> ResultOf<Option<String>> {
    let mut url = format!("{SITE}/feeds/posts/summary?alt=json");
    let term = if exact {
        format!("label:\"{series}\"")
    } else {
        series.to_owned()
    };
    parameter(&mut url, "q", &format!("\"جميع الفصول\" {term}"));
    let data = xhr_json(&format!("{url}&max-results=5"))?;
    let rows = entries(&data)?;
    let mut matches = rows.iter().filter(|entry| fields(entry).is_ok());
    let Some(entry) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some()
        || (exact
            && !list(&entry["category"], "term")
                .iter()
                .any(|term| term == series))
    {
        return Err(BAD.into());
    }
    Ok(Some(path_of(entry, SITE)?))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = post(SITE, path, "default")?;
    let (title, art) = fields(&row)?;
    let doc = public(Node::parse(required(&row["content"]["$t"])?)?)?;
    let key = format!("{SITE}/{path}");
    let cover_url = doc
        .select_first("img[src]")?
        .and_then(|img| img.attr("src"))
        .and_then(|src| at(&key, &src).ok())
        .and_then(|url| cover(Some(&original(&url))))
        .or_else(|| cover(art.as_deref()));
    let text = doc.text();
    let mut description = text.split_once("القصة:").map(|p| {
        p.1.split("جميع الفصول")
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    });
    if let Some((names, _)) = text.split_once("التصنيف:") {
        let (latin, arabic) = names.split_at(
            names
                .find(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
                .unwrap_or(names.len()),
        );
        let other = [latin.trim(), arabic.trim().trim_end_matches('.')]
            .into_iter()
            .filter(|s| !s.is_empty() && *s != title.as_str())
            .collect::<Vec<_>>();
        detail_line(&mut description, "أسماء أخرى", &other.join("، "));
    }
    let series = label(&row);
    let genres = list(&row["category"], "term")
        .into_iter()
        .filter(|t| Some(t) != series.as_ref())
        .collect();
    Ok(BookDetails {
        key,
        title,
        cover_url,
        author: None,
        status: None,
        description,
        genres,
    })
}
fn reader_label(path: &str) -> ResultOf<String> {
    let series = label(&post(SITE, path, "default")?).ok_or(BAD)?;
    let data = xhr_json(&format!(
        "{SITE}/feeds/posts/default/-/{}?alt=json&max-results=25",
        encode(&series)
    ))?;
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries(&data)? {
        let Some(html) = entry["content"]["$t"].as_str() else {
            continue;
        };
        for link in html.split("://mangaoriginread.blogspot.com/").skip(1) {
            let Some((post_path, _)) = link.split_once(".html") else {
                continue;
            };
            let candidate = format!("{post_path}.html");
            if validate(&candidate).is_err() || !seen.insert(candidate.clone()) {
                continue;
            }
            if seen.len() > 5 {
                return Err(LIMIT.into());
            }
            match post(READER, &candidate, "summary") {
                Ok(row) => {
                    if let Some(label) = label(&row) {
                        return Ok(label);
                    }
                }
                Err(code) if code == "source.removed" => continue,
                Err(code) => return Err(code),
            }
        }
    }
    Err(BAD.into())
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let label = reader_label(path)?;
    complete_index(path, n, |work, page| label_page(work, &label, page))
}
fn label_page(path: &str, label: &str, n: u32) -> ResultOf<ChapterPage> {
    let url = format!(
        "{READER}/feeds/posts/summary/-/{}?alt=json&start-index={}&max-results=50",
        encode(label),
        u64::from(n - 1) * 50 + 1
    );
    let data = xhr_json(&url)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in entries(&data)?.iter().rev() {
        chapters.push(chapter(
            path,
            &path_of(row, READER)?,
            required(&row["title"]["$t"])?,
            None,
        )?);
        dates.push(string(&row["published"]["$t"]).unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    let count = scalar(&data["feed"]["openSearch$totalResults"]["$t"])?
        .parse::<u64>()
        .map_err(|_| BAD)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: count > 50 * u64::from(n),
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = post(READER, id, "default")?;
    let doc = public(Node::parse(required(&data["content"]["$t"])?)?)?;
    let mut links = vec![];
    for img in doc.select("img")? {
        links.push(original(&image(READER, &need(&img, "@src")?)?));
    }
    direct(links)
}
