//! MultiChan and HenChan share cards, public metadata and fullimg lists.
use crate::{SITE, reader::*};

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix("manga/")
        .and_then(|s| s.strip_suffix(".html"))
        .ok_or(DENIED)?;
    if slug.is_empty()
        || slug.len() > 300
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn cards(url: &str, mode: &str) -> ResultOf<BookPage> {
    let mut books = vec![];
    let doc = document(&format!("{SITE}/{url}"))?;
    for card in doc.select("div.content_row")? {
        if super::GALLERY
            && mode == "search"
            && card
                .select("div.item")?
                .iter()
                .any(|node| node.text().trim() == "Тип")
        {
            continue;
        }
        let path = href(&card.select_first("h2 > a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let img = card.select_first("img")?.and_then(|el| el.attr("src"));
        if super::GALLERY && img.as_deref().is_some_and(blurred) {
            continue;
        }
        books.push(book(
            &path,
            &card.attr("title").ok_or(BAD)?,
            img.as_deref(),
        )?);
    }
    let has_next_page = doc.select("a")?.iter().any(|a| {
        let text = a.text();
        text.contains("Вперед") || (mode == "search" && text.contains("Далее"))
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut info = std::collections::BTreeMap::new();
    for row in doc.select("#info_wrap .row, #info_wrap tr")? {
        if let (Some(label), Some(value)) =
            (row.select_first(".item")?, row.select_first(".item2")?)
        {
            info.insert(label.text(), value.text());
        }
    }
    let mut genres = info.remove("Тип").into_iter().collect::<Vec<_>>();
    genres.extend(
        doc.select(".sidetags ul a:last-child")?
            .iter()
            .map(Node::text),
    );
    let src = doc.select_first("img#cover")?.and_then(|el| el.attr("src"));
    if super::GALLERY && src.as_deref().is_some_and(blurred) {
        return Err(DENIED.into());
    }
    let status = info.get("Загружено").and_then(|s| {
        if s.contains("перевод завершен") {
            Some("Completed".into())
        } else if s.contains("перевод продолжается") {
            Some("Ongoing".into())
        } else {
            None
        }
    });
    Ok(BookDetails {
        key,
        title: doc
            .select_first("title")?
            .ok_or(BAD)?
            .text()
            .split(" »")
            .next()
            .ok_or(BAD)?
            .into(),
        cover_url: cover(src.as_deref()),
        author: info.remove("Автор"),
        genres,
        status,
        description: doc.select_first("div#description")?.map(|el| el.text()),
    })
}

pub fn blurred(src: &str) -> bool {
    src.to_ascii_lowercase().contains("/manganew_thumbs_blur/")
}

pub fn number(title: &str) -> Option<f32> {
    let lower = title.to_lowercase();
    ["глава ", "часть "].iter().find_map(|tag| {
        let tail = lower.split_once(tag)?.1.trim_start();
        let end = tail
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(tail.len());
        tail[..end].trim_end_matches('.').parse().ok()
    })
}

pub fn full_images(path: &str) -> ResultOf<Images> {
    let body = fetch(&format!("{SITE}/{path}"), false)?;
    let tail = body
        .split_once("\"fullimg\"")
        .ok_or(BAD)?
        .1
        .trim_start()
        .strip_prefix(':')
        .ok_or(BAD)?
        .trim_start()
        .strip_prefix('[')
        .ok_or(BAD)?;
    let mut quoted = false;
    let mut escaped = false;
    let end = tail
        .find(|c| {
            if escaped {
                escaped = false;
            } else if c == '\\' && quoted {
                escaped = true;
            } else if c == '"' {
                quoted = !quoted;
            } else if c == ']' && !quoted {
                return true;
            }
            false
        })
        .ok_or(BAD)?;
    let values = tail[..end].trim().trim_end_matches(',');
    let pages: Vec<String> = serde_json::from_str(&format!("[{values}]")).map_err(|_| BAD)?;
    if pages.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    if pages.len() > 1024 {
        return Err(LIMIT.into());
    }
    Ok(Images::Direct(
        pages
            .iter()
            .map(|s| image(SITE, s))
            .collect::<ResultOf<_>>()?,
    ))
}
