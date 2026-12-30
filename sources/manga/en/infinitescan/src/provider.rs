//! Public gallery and JSON page counts. See InfiniteScan.kt:37–129 and NOTICE.
use crate::{SITE, reader::*};
use omnira_source_sdk::{host::http, templates::embedded};
use std::collections::BTreeSet;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(slug: &str) -> ResultOf<()> {
    if slug.len() > 100
        || slug.split('-').any(|word| {
            word.is_empty()
                || !word
                    .bytes()
                    .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit())
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn title(slug: &str) -> String {
    const SMALL: &[&str] = &[
        "a", "an", "and", "as", "at", "by", "for", "in", "of", "on", "or", "the", "to",
    ];
    slug.split('-')
        .enumerate()
        .map(|(i, word)| {
            let mut word = word.to_owned();
            if i == 0 || !SMALL.contains(&word.as_str()) {
                // validate accepts only nonempty ASCII words.
                word[..1].make_ascii_uppercase();
            }
            word
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// Only literal gallery references from the site's own module. No script
// evaluation, external scripts, gallery crawling or inferred network grants.
fn gallery() -> ResultOf<(Vec<String>, String)> {
    let script = document(&format!("{SITE}/"))?
        .select_first("script[type=module][src]")?
        .ok_or(BAD)?;
    let source = script.attr("src").ok_or(BAD)?;
    if !source.ends_with(".js") || source.contains(['?', '#']) {
        return Err(DENIED.into());
    }
    let body = fetch(&format!("{SITE}/{}", local_path(&source)?), false)?;
    let mut list = vec![];
    let mut unique = BTreeSet::new();
    for tail in body.split("/gallery/").skip(1) {
        let Some((slug, _)) = tail.split_once(".webp") else {
            continue;
        };
        if validate(slug).is_ok() && !slug.ends_with("-thumb-small") && unique.insert(slug) {
            list.push(slug.to_owned());
            if list.len() > 1024 {
                return Err(LIMIT.into());
            }
        }
    }
    if list.is_empty() {
        return Err(BAD.into());
    }
    Ok((list, body))
}

fn counts(slug: &str) -> ResultOf<Option<Value>> {
    validate(slug)?;
    let mut req = HostHttpRequest::get(format!("{SITE}/json/{slug}.json"));
    req.allow_redirects = false;
    req.use_cookies = false;
    let res = http::request(&req)?;
    if res.final_url != req.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 => {}
        404 => return Ok(None),
        401 | 403 => return Err(DENIED.into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let mut data = embedded::document(&res.body).map_err(|_| BAD)?;
    let map = data.get_mut(slug).ok_or(BAD)?.take();
    let rows = map.as_object().ok_or(BAD)?;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(BAD.into());
    }
    for (key, pages) in rows {
        let number = number(key)?;
        if key != &format!("chapter_{number:03}")
            || !pages.as_u64().is_some_and(|v| (1..=1024).contains(&v))
        {
            return Err(BAD.into());
        }
    }
    Ok(Some(map))
}

fn number(key: &str) -> ResultOf<u32> {
    key.strip_prefix("chapter_")
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| BAD.into())
}

pub fn catalog(mode: &str, query: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if !matches!(mode, "popular" | "search") {
        return Err(UNSUPPORTED.into());
    }
    // Two lookups after the home and script, regardless of gallery size.
    // A 404 identifies artwork, not a deleted source or a broken catalog.
    let (slugs, _) = gallery()?;
    let q = query.trim().to_lowercase();
    let mut selected = slugs
        .iter()
        .filter(|s| title(s).to_lowercase().contains(&q))
        .skip((page - 1) as usize * 2);
    let mut books = vec![];
    for slug in selected.by_ref().take(2) {
        if counts(slug)?.is_some() {
            books.push(book(
                slug,
                &title(slug),
                Some(&format!("/gallery/{slug}.webp")),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: selected.next().is_some(),
    })
}

pub fn details(slug: &str) -> ResultOf<BookDetails> {
    counts(slug)?.ok_or("source.removed")?;
    Ok(BookDetails {
        key: format!("{SITE}/{slug}"),
        title: title(slug),
        cover_url: Some(format!("{SITE}/gallery/{slug}.webp")),
        author: None,
        status: None,
        genres: vec![],
        description: None,
    })
}

pub fn chapters(slug: &str, page: u32) -> ResultOf<Index> {
    let map = counts(slug)?.ok_or("source.removed")?;
    let mut numbers: Vec<u32> = map
        .as_object()
        .ok_or(BAD)?
        .keys()
        .map(|v| number(v))
        .collect::<ResultOf<_>>()?;
    numbers.sort_unstable_by(|a, b| b.cmp(a));
    let mut chapters = vec![];
    if page == 1 {
        for n in numbers {
            chapters.push(chapter(
                slug,
                &n.to_string(),
                &format!("Chapter {n}"),
                Some(n as f32),
            )?);
        }
    }
    let mut publication = Publication::titled(&title(slug));
    publication.current_index = Some(map);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

fn deployment(script: &str) -> ResultOf<&str> {
    let mut found = None;
    for (index, _) in script.match_indices("https://pub-") {
        let quote = script.as_bytes()[..index].last().copied();
        if !matches!(quote, Some(b'"' | b'\'')) {
            continue;
        }
        let raw = script[index + "https://".len()..]
            .split(['"', '\'', '/'])
            .next()
            .ok_or(DENIED)?;
        let host = &script[index..index + "https://".len() + raw.len()];
        let id = raw
            .strip_prefix("pub-")
            .and_then(|s| s.strip_suffix(".r2.dev"))
            .ok_or(DENIED)?;
        if id.is_empty()
            || id.len() > 59
            || !id
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(DENIED.into());
        }
        if found.is_some_and(|previous| previous != host) {
            return Err(DENIED.into());
        }
        found = Some(host);
    }
    found.ok_or_else(|| DENIED.into())
}

pub fn images(work: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let n: u32 = id.parse().map_err(|_| DENIED)?;
    let length = work
        .index()?
        .get(format!("chapter_{n:03}"))
        .and_then(Value::as_u64)
        .ok_or(DENIED)?;
    let (slugs, script) = gallery()?;
    let slug: &str = work;
    if !slugs.iter().any(|s| s == slug) {
        return Err(DENIED.into());
    }
    let bucket = deployment(&script)?;
    // The regional reader marks this exact one-chapter origin for review.
    // A legacy request has no such review and is refused by the adapter.
    let folder = format!("{bucket}/book/{slug}/Chapter_{n:03}");
    Ok(Images::Direct(
        (1..=length)
            .map(|p| format!("{folder}/{p:02}.webp"))
            .collect(),
    ))
}
