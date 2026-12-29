use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

#[path = "../../../../../templates/mihon_regional/blogger.rs"]
mod blogger;
pub use blogger::validate;
use blogger::{alternate, entries, tagged};

pub fn filters() -> Vec<FilterDef> {
    [("label", "หมวดหมู่"), ("status", "สถานะ"), ("type", "ประเภท")]
        .into_iter()
        .map(|(id, label)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        })
        .collect()
}

fn mobile(path: &str) -> ResultOf<Node> {
    validate(path)?;
    document(&format!("{SITE}/{path}?m=1"))
}

fn full_size(src: Option<&str>) -> Option<String> {
    let mut found = false;
    Some(
        src?.split('/')
            .map(|part| {
                let head = part.split('-').next().unwrap_or("");
                if !found && head.strip_prefix('s').is_some_and(|n| decimal(n).is_ok()) {
                    found = true;
                    "s1600"
                } else {
                    part
                }
            })
            .collect::<Vec<_>>()
            .join("/"),
    )
}

fn search(n: u32, terms: &str) -> ResultOf<BookPage> {
    let response = xhr_json(&format!(
        "{SITE}/feeds/posts/summary?alt=json&q={}&orderby=updated&max-results=21&start-index={}",
        encode(terms),
        (n - 1) * 20 + 1
    ))?;
    let list = entries(&response)?;
    let mut books = vec![];
    for row in list.iter().take(20).filter(|row| tagged(row, "Series")) {
        let thumb = full_size(row["media$thumbnail"]["url"].as_str());
        books.push(book(
            alternate(row)?,
            required(&row["title"]["$t"])?,
            thumb.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: list.len() > 20,
    })
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut terms = String::from("label:\"Series\"");
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let doc = mobile(&path)?;
        if doc.select_first(".hartomy-bookmark-btn")?.is_some() {
            return Ok(one_book(parse(&path, &doc)?));
        }
        for el in doc.select("[itemtype*='BreadcrumbList'] [itemprop='itemListElement']:nth-child(2) [itemprop='item']")? {
            if let Some(label) = el.attr("title").filter(|s| !s.is_empty() && s.parse::<f32>().is_err() && !s.contains('"')) {
                terms.push_str(&format!(" label:\"{label}\""));
                let mut result = search(1, &terms)?;
                result.books.truncate(1);
                result.has_next_page = false;
                return Ok(result);
            }
        }
        return Err(BAD.into());
    }
    if filters.iter().any(|f| !f.value.trim().is_empty()) {
        let doc = document(&format!("{SITE}/?m=1"))?;
        for f in filters {
            let values = doc.select(&format!("form.filter-box input[name='{}']", f.id))?;
            for label in f.value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                if label.contains('"')
                    || !values
                        .iter()
                        .any(|el| el.attr("value").as_deref() == Some(label))
                {
                    return Err(UNSUPPORTED.into());
                }
                terms.push_str(&format!(" label:\"{label}\""));
            }
        }
    }
    if !q.is_empty() {
        terms.push(' ');
        terms.push_str(q);
    }
    search(n, &terms)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    parse(path, &mobile(path)?)
}

fn parse(path: &str, doc: &Node) -> ResultOf<BookDetails> {
    let meta = doc.select_first(".hartomy-bookmark-btn")?.ok_or(BAD)?;
    let body = doc.select_first("div.post-body")?.ok_or(BAD)?;
    let mut genres = vec![];
    genres.extend(meta.attr("data-type"));
    for tag in doc.select(".genreManga a[rel='tag']")? {
        let label = tag.text();
        if !genres.contains(&label) {
            genres.push(label);
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(doc, "h1.entry-judul")?.ok_or(BAD)?,
        cover_url: cover(full_size(meta.attr("data-image").as_deref()).as_deref()),
        author: field(
            &body,
            ".infonya.author > span, .infoTambahan > .authorKomik",
        )?
        .filter(|s| s != "-"),
        description: field(&body, ".descManga, #sinop")?,
        genres,
        status: meta
            .attr("data-status")
            .filter(|s| matches!(s.as_str(), "Ongoing" | "Completed")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 4 {
        return Err(LIMIT.into());
    }
    let doc = mobile(path)?;
    let label = doc
        .select("div.post-body script")?
        .iter()
        .find_map(|el| {
            let raw = el.outer_html();
            let tail = raw
                .split_once("label_chapter")?
                .1
                .trim_start()
                .strip_prefix('=')?
                .trim_start();
            tail.strip_prefix('"')?
                .split_once('"')
                .map(|(value, _)| value.to_owned())
        })
        .ok_or(BAD)?;
    if matches!(label.as_str(), "" | "." | "..") || label.len() > 512 || label.contains(['/', '\\'])
    {
        return Err(DENIED.into());
    }
    let mut start = 1;
    for page in 1..=n {
        let response = xhr_json(&format!(
            "{SITE}/feeds/posts/summary/-/{}?alt=json&orderby=published&max-results=150&start-index={start}",
            encode(&label)
        ))?;
        let list = entries(&response)?;
        let count = |key: &str| {
            required(&response["feed"][key]["$t"])?
                .parse::<usize>()
                .map_err(|_| BAD.to_owned())
        };
        if count("openSearch$startIndex")? != start {
            return Err(BAD.into());
        }
        start += list.len();
        let more = !list.is_empty() && start <= count("openSearch$totalResults")?;
        if n == page {
            let mut chapters = vec![];
            for row in list.iter().filter(|r| !tagged(r, "Series")) {
                chapters.push(chapter(
                    path,
                    alternate(row)?,
                    required(&row["title"]["$t"])?,
                    None,
                )?);
            }
            return Ok(ChapterPage {
                chapters,
                has_next_page: more,
            });
        }
        if !more {
            break;
        }
    }
    Err(BAD.into())
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let mut urls = vec![];
    for img in mobile(id)?.select("#readarea img")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
