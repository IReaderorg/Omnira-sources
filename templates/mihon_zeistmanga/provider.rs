//! Keiyoushi ZeistManga.kt, ZeistMangaDto.kt and local overrides. Apache-2.0.
use crate::reader::*;
use crate::{
    AUTHOR, BLOCK, CARD_TITLE, CARDS, CHAPTER, DESC, EXCLUDE, FILTERS, INFO, LABEL, LATEST, LINK,
    NEW_FEED, PROFILE, SERIES, SITE, SITE_ID, STATUS, TAGS, THUMB, VALUE,
};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    FILTERS
        .iter()
        .map(|(id, choices)| FilterDef::Select {
            id: id.to_string(),
            label: id.to_string(),
            options: std::iter::once("All".to_string())
                .chain(choices.iter().map(|s| s.to_string()))
                .collect(),
        })
        .collect()
}

#[path = "../mihon_regional/blogger.rs"]
mod blogger;
pub use blogger::validate;
use blogger::{alternate, entries, local, tagged};

#[path = "summary.rs"]
mod summary;

fn post(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let response = json(&format!(
        "{SITE}/feeds/posts/default/?alt=json&path={}",
        encode(&format!("/{path}"))
    ))?;
    let [row] = entries(&response)? else {
        return Err(BAD.into());
    };
    if alternate(row)? != path {
        return Err(DENIED.into());
    }
    Ok(row.clone())
}

fn cards(doc: &Node, selector: &str, title: &str, anchor: &str) -> ResultOf<BookPage> {
    let mut books = vec![];
    for card in doc.select(selector)? {
        let link = if anchor.is_empty() {
            card.attr("href")
        } else {
            card.select_first(anchor)?.and_then(|a| a.attr("href"))
        }
        .ok_or(BAD)?;
        let title = card.select_first(title)?.ok_or(BAD)?.text();
        let img = card.select_first("img")?.and_then(|el| el.attr("src"));
        books.push(book(local(&link)?, &title, img.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let empty = BookPage {
        books: vec![],
        has_next_page: false,
    };
    if mode == "popular" && LATEST {
        if n != 1 {
            return Ok(empty);
        }
        return cards(&document(&format!("{SITE}/"))?, CARDS, CARD_TITLE, LINK);
    }
    let mut query = String::from("{");
    for label in SERIES {
        query.push_str(&format!("label:\"{label}\" "));
    }
    query.push('}');
    for label in EXCLUDE {
        query.push_str(&format!("-label:\"{label}\" "));
    }
    let linked_label = if summary::enabled() {
        summary::linked_label(q)?
    } else {
        None
    };
    if let Some(label) = linked_label {
        query.push_str(&format!("label:\"{label}\""));
    } else if !q.is_empty() {
        query.push_str(q);
    } else if mode == "search" {
        for f in filters.iter().filter(|f| f.value != "All") {
            query.push_str(&format!("label:\"{}\" ", f.value));
        }
    }
    let query = encode(query.trim());
    let page = format!("max-results=21&start-index={}", (n - 1) * 20 + 1);
    let feed = if summary::enabled() {
        "summary"
    } else {
        "default"
    };
    let api = format!("{SITE}/feeds/posts/{feed}/?alt=json");
    let mut books = vec![];
    let data = if linked_label.is_none() && q.starts_with(&format!("{SITE}/")) {
        if n != 1 {
            return Ok(empty);
        }
        if summary::enabled() {
            return Ok(one_book(details(local(q)?)?));
        }
        let row = post(local(q)?)?;
        serde_json::json!({"feed":{"entry":[row]}})
    } else if mode != "search" {
        json(&format!("{api}&orderby=published&{page}&q={query}"))?
    } else if SITE_ID == "hanmokkuscan" && !q.is_empty() {
        let doc = document(&format!("{SITE}/search?q={query}&{page}"))?;
        return cards(&doc, "div.grid.gtc-f141a > div", "a.ck", "a");
    } else {
        json(&format!("{api}&q={query}&{page}"))?
    };
    let rows = entries(&data)?;
    for row in rows.iter().take(20) {
        if EXCLUDE.iter().any(|tag| tagged(row, tag))
            || (summary::enabled() && !SERIES.iter().any(|tag| tagged(row, tag)))
        {
            continue;
        }
        let mut thumb = row["media$thumbnail"]["url"].as_str().map(str::to_string);
        if !summary::enabled()
            && thumb.is_none()
            && let Some(html) = row["content"]["$t"].as_str()
        {
            thumb = Node::parse(html)?
                .select_first("img")?
                .and_then(|el| el.attr("src"));
        }
        books.push(book(
            alternate(row)?,
            required(&row["title"]["$t"])?,
            thumb.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: rows.len() == 21,
    })
}

fn text(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    if selector.is_empty() {
        return Ok(None);
    }
    Ok(doc
        .select_first(selector)?
        .map(|el| el.text())
        .filter(|s| !s.trim().is_empty()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let profile = doc.select_first(PROFILE)?.ok_or(BAD)?;
    let title = if summary::enabled() {
        summary::heading(&doc)?
    } else {
        let row = post(path)?;
        if EXCLUDE.iter().any(|tag| tagged(&row, tag)) {
            return Err(DENIED.into());
        }
        required(&row["title"]["$t"])?.into()
    };
    let mut genres = vec![];
    if !TAGS.is_empty() {
        genres.extend(profile.select(TAGS)?.iter().map(Node::text));
    }
    let mut author = text(&profile, AUTHOR)?;
    let mut status = text(&profile, STATUS)?;
    for line in profile.select(INFO)? {
        let label = text(&line, LABEL)?.unwrap_or_else(|| line.text());
        let value = text(&line, VALUE)?;
        if author.is_none()
            && ["Author", "Autor", "Mangaka", "الكاتب", "Yazar"]
                .iter()
                .any(|s| label.contains(s))
        {
            author = value;
        } else if status.is_none()
            && ["Status", "Estado", "Durum", "الحالة"]
                .iter()
                .any(|s| label.contains(s))
        {
            status = value;
        } else if TAGS.is_empty() && (label.contains("Genre") || label.contains("Gênero")) {
            genres.extend(line.select("dd a")?.iter().map(Node::text));
        }
    }
    let thumb = profile.select_first(THUMB)?.and_then(|el| el.attr("src"));
    let description = if SITE_ID == "lightsaberscanlation" {
        let mut after = false;
        let mut paragraphs = vec![];
        for node in profile.select("h3, p")? {
            if node.outer_html().starts_with("<h3") {
                after = node.text().contains("Sinopsis");
            } else if after {
                paragraphs.push(node.text());
            }
        }
        Some(paragraphs.join("\n\n"))
    } else {
        text(&profile, DESC)?
    };
    Ok(BookDetails {
        key,
        title,
        author,
        status,
        description,
        genres,
        cover_url: cover(thumb.as_deref()),
    })
}

fn quoted<'a>(s: &'a str, marker: &str) -> Option<&'a str> {
    let rest = s.split_once(marker)?.1.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(*c, '\'' | '"'))?;
    rest.get(1..)?.split_once(quote).map(|(s, _)| s)
}

fn feed_url(doc: &Node, path: &str) -> ResultOf<String> {
    let api = format!("{SITE}/feeds/posts/default/-");
    let category = encode(CHAPTER);
    let by_label = |s: &str| format!("{api}/{category}/{}", encode(s));
    let attr = |selector: &str, key: &str| {
        doc.select_first(selector)?
            .and_then(|el| el.attr(key))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| BAD.to_string())
    };
    match SITE_ID {
        "leitorreverse" | "reuomanga" | "apenasumafa" | "pinkrosa" => {
            return Ok(by_label(&attr(".chapter_get", "data-labelchapter")?));
        }
        "comicverse" => return Ok(by_label(&attr("[data-label]", "data-label")?)),
        "aesirscans" => {
            return Ok(by_label(
                attr("#chapterlist", "data-label")?
                    .replace(['\'', ','], "")
                    .trim(),
            ));
        }
        "traducoesdolipe" => {
            for script in doc.select("script")? {
                let raw = script.outer_html();
                if raw.contains("catNameProject")
                    && let Some(name) = quoted(&raw, "(")
                {
                    return Ok(by_label(name));
                }
            }
            return Err(BAD.into());
        }
        _ => {}
    }
    let (selector, marker) = if SITE_ID == "kazescans" {
        ("script", "loadChapterGrid(")
    } else {
        ("#clwd > script", "clwd.run(")
    };
    for script in doc.select(selector)? {
        if let Some(name) = quoted(&script.outer_html(), marker) {
            return Ok(if NEW_FEED {
                format!("{api}/{}", encode(name))
            } else {
                by_label(name)
            });
        }
    }
    if !NEW_FEED && let Some(el) = doc.select_first("#myUL > script[src]")? {
        let src = el.attr("src").ok_or(BAD)?;
        let route = src.split_once('?').ok_or(BAD)?.0;
        if !route.starts_with("/feeds/posts/")
            || route.contains('%') && route.to_ascii_lowercase().contains("%2e")
        {
            return Err(DENIED.into());
        }
        return Ok(format!("{SITE}{route}"));
    }
    if let Some(script) = doc.select_first("#latest > script")? {
        let raw = script.outer_html();
        let tail = raw.split_once("label").ok_or(BAD)?.1;
        let label = quoted(tail, "=").ok_or(BAD)?;
        return Ok(format!("{api}/{}", encode(label)));
    }
    let row = post(path)?;
    if tagged(&row, CHAPTER) {
        return Err(DENIED.into());
    }
    Ok(by_label(required(&row["title"]["$t"])?))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 4 {
        return Err(LIMIT.into());
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let (feed, label) = if summary::enabled() {
        let Some((feed, label)) = summary::index(&doc)? else {
            return Ok(ChapterPage {
                chapters: if n == 1 {
                    vec![chapter(path, path, "One-shot", None)?]
                } else {
                    vec![]
                },
                has_next_page: false,
            });
        };
        (feed, Some(label))
    } else {
        (feed_url(&doc, path)?, None)
    };
    let mut start = 1;
    let mut chapters = vec![];
    // Blogger may cut a response at its byte limit before 150 entries.
    for index in 1..=n {
        let data = json(&format!(
            "{feed}?alt=json&start-index={start}&max-results=150"
        ))?;
        let list = entries(&data)?;
        let total = data["feed"]["openSearch$totalResults"]["$t"]
            .as_str()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(list.len());
        start += list.len();
        let more = !list.is_empty() && start <= total;
        if index == n {
            let mut dates = vec![];
            for row in list.iter().filter(|r| tagged(r, CHAPTER)) {
                let normalized;
                let title = if let Some(label) = &label {
                    if tagged(row, "Series") || !tagged(row, label) {
                        continue;
                    }
                    dates.push(
                        row["published"]["$t"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                    );
                    normalized = required(&row["title"]["$t"])?
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    normalized.as_str()
                } else {
                    required(&row["title"]["$t"])?
                };
                chapters.push(chapter(path, alternate(row)?, title, None)?);
            }
            if label.is_some() {
                upload_dates(&mut chapters, &dates);
            }
        }
        if !more || index == n {
            return Ok(ChapterPage {
                chapters,
                has_next_page: more,
            });
        }
    }
    Err(BAD.into())
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    validate(id)?;
    let doc = document(&format!("{SITE}/{id}"))?;
    if summary::enabled() {
        return summary::images(&doc, path == id);
    }
    let mut urls = vec![];
    if SITE_ID == "traducoesdolipe" {
        let script = doc
            .select_first(".chapter script")?
            .ok_or(BAD)?
            .outer_html();
        let start = script.find("=[").ok_or(BAD)? + 1;
        let end = script[start..].find(']').ok_or(BAD)? + start;
        let raw: Vec<String> = serde_json::from_str(&script[start..=end]).map_err(|_| BAD)?;
        for src in raw {
            urls.push(image(SITE, &src)?);
        }
        return Ok(Images::Direct(urls));
    }
    let mut selector = format!("{BLOCK} img[src]");
    let content = match SITE_ID {
        "galaxscanlator" | "inazumanga" => {
            let raw = doc.select_first("#zeist-raw-data")?.ok_or(BAD)?.text();
            if !raw.contains("<img") || raw.contains("drive.google.com") {
                return Err(UNSUPPORTED.into());
            }
            Node::parse(&raw)?
        }
        "aesirscans" => {
            doc.select_first("article.hentry")?.ok_or(DENIED)?;
            selector = "img[src]".into();
            Node::parse(required(&post(id)?["content"]["$t"])?)?
        }
        "lightsaberscanlation" => {
            selector = format!("{BLOCK}[src]");
            doc
        }
        _ => doc,
    };
    for img in content.select(&selector)? {
        let src = img.attr("src").ok_or(BAD)?;
        if SITE_ID != "kazescans" || !src.contains("on-izleme") {
            urls.push(image(SITE, &src)?);
        }
    }
    Ok(Images::Direct(urls))
}
