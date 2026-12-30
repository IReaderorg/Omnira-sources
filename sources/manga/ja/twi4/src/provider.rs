use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;

const ROOT: &str = "comics/twi4";
const CARDS: &str =
    "#lineup_recent > div > section, #lineup > div > section:not(.zadankai):not([id])";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix("comics/twi4/")
        .and_then(|s| s.strip_suffix('/'))
        .ok_or(DENIED)?;
    if slug.is_empty()
        || slug.starts_with("zadankai")
        || slug.starts_with("others")
        || slug.ends_with("html")
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn work(a: &Node) -> ResultOf<String> {
    let href = a.attr("href").ok_or(BAD)?;
    let url = image(&format!("{SITE}/{ROOT}"), &href)?;
    let path = url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path.into())
}

fn quoted(text: &str) -> Option<&str> {
    Some(text.split_once('『')?.1.rsplit_once('』')?.0)
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n != 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let direct = q
        .strip_prefix(&format!("{SITE}/{ROOT}/"))
        .and_then(|s| s.split('/').next());
    let mut seen = std::collections::BTreeSet::new();
    for row in document(&format!("{SITE}/{ROOT}"))?.select(CARDS)? {
        let Some(a) = row.select_first("div.hgroup > h3 > a")? else {
            continue;
        };
        let path = work(&a)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let title = a.text();
        if direct.map_or_else(
            || title.to_lowercase().contains(&q.to_lowercase()),
            |s| path == format!("{ROOT}/{s}/"),
        ) {
            let img = row
                .select_first("div.figgroup > figure > a > img")?
                .and_then(|el| el.attr("src"))
                .filter(|v| !v.trim().is_empty());
            let art = img.and_then(|v| join(&format!("{SITE}/{ROOT}/"), v.trim()).ok());
            let mut item = book(&path, &title, art.as_deref())?;
            item.author = row.select_first("div.hgroup > p")?.map(|el| el.text());
            books.push(item);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = doc.select_first("title")?.ok_or(BAD)?.text();
    let img = doc
        .select_first("#introduction > header > div > h2 > img")?
        .and_then(|el| el.attr("src"))
        .filter(|v| !v.trim().is_empty());
    let art = img.and_then(|v| join(&key, v.trim()).ok());
    let mut author = None;
    for staff in doc.select("#introduction > div > section > header > div > h3")? {
        let Some(role) = staff.select_first("small")? else {
            continue;
        };
        if matches!(role.text().trim().trim_end_matches('：'), "原作" | "作者") {
            author = staff.select_first("span")?.map(|el| el.text());
        }
    }
    let mut status = None;
    for row in document(&format!("{SITE}/{ROOT}"))?.select(CARDS)? {
        if let Some(a) = row.select_first("div.hgroup > h3 > a")?
            && work(&a)? == path
        {
            let completed = row
                .select_first("ul > li:last-child > em.is-completed")?
                .is_some();
            status = Some(if completed { "Completed" } else { "Ongoing" }.into());
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: quoted(&title).unwrap_or(&title).into(),
        author,
        description: doc
            .select_first("#introduction > div > div > p")?
            .map(|el| el.text()),
        cover_url: cover(art.as_deref()),
        genres: vec![],
        status,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let base = format!("{SITE}/{path}");
        for row in document(&base)?.select("#backnumbers > div > ul > li")? {
            let Some(a) = row.select_first("a")? else {
                continue;
            };
            let url = join(&base, a.attr("href").ok_or(BAD)?.trim())?;
            local_path(&url)?;
            let id = url.strip_prefix(&base).ok_or(DENIED)?;
            let text = a.text();
            let num = text
                .rsplit_once(" #")
                .and_then(|(_, num)| num.parse::<u32>().ok());
            let title = match (quoted(&text), num) {
                (Some(name), Some(num)) => format!("{num} - {name}"),
                _ => text,
            };
            chapters.push(chapter(path, id, &title, num.map(|v| v as f32))?);
        }
        chapters.sort_by(|a, b| {
            b.number
                .partial_cmp(&a.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{path}{id}");
    let doc = document(&url)?;
    let src = doc
        .select_first("article.comic div > div > p > img")?
        .and_then(|el| el.attr("src"))
        .ok_or(BAD)?;
    if src.trim().is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(vec![join(&url, src.trim())?]))
}
