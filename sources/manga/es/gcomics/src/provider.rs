use crate::{SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    select,
    terms,
    at,
    shown,
    gallery,
    option_fields
);

pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("tipo", "Tipo (Todo, Webtoons, Comics)")])
}

pub fn validate(path: &str) -> ResultOf<()> {
    if local_path(&format!("{SITE}/{path}"))? != path || path.contains("/episode/") {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(_: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with("https://") && n == 1 {
        let tail = public_link(q, &["www.gcomics.online"])?;
        let raw = tail.split('?').next().ok_or(BAD)?.trim_end_matches('/');
        let parts: Vec<_> = raw.split('/').collect();
        let path = match parts.as_slice() {
            ["webtoon", _] => {
                let doc = page(&format!("{SITE}/{raw}/"))?;
                let home = need(&doc, "main .index-ep a@href")?;
                let path = local_path(&home)?;
                if !path.starts_with("serie/") {
                    return Err(DENIED.into());
                }
                format!("{}/", path.trim_end_matches('/'))
            }
            ["serie" | "comic", _] | [_] => format!("{raw}/"),
            _ => return Err(DENIED.into()),
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let choice = filter_text(f, "tipo").to_lowercase();
    for (skip, section, selector) in [
        ("comics", "", " .biblio a[href*='/serie/']"),
        ("webtoons", "/comics/", "main .wp-caption a"),
    ] {
        if choice == skip || n > 1 {
            continue;
        }
        let url = format!("{SITE}{section}");
        for node in page(&url)?.select(selector.trim())? {
            if !section.is_empty() && node.select_first("img")?.is_none() {
                continue;
            }
            let mut path = href(&node)?;
            if !path.ends_with('/') {
                path.push('/');
            }
            validate(&path)?;
            let raw = path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .ok_or(BAD)?
                .replace('-', " ");
            if !raw.to_lowercase().contains(&q.to_lowercase()) {
                continue;
            }
            let mut chars = raw.chars();
            let name = format!(
                "{}{}",
                chars.next().ok_or(BAD)?.to_uppercase(),
                chars.as_str()
            );
            let art = select(&node, "img@src")?.and_then(|v| at(&url, &v).ok());
            books.push(book(&path, &name, art.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn comic(doc: &Node) -> ResultOf<String> {
    Ok(need(doc, "title")?
        .trim_end_matches(" - Gcomics")
        .trim()
        .into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let series = path.starts_with("serie/");
    let authors = terms(&doc, "main a[href*='/autor/']")?;
    let image = select(
        &doc,
        if series {
            "main img.taxo-banner@src"
        } else {
            "main img@src"
        },
    )?;
    Ok(BookDetails {
        key: url,
        title: if series {
            need(&doc, "main h2")?
        } else {
            comic(&doc)?
        },
        cover_url: cover(image.as_deref()),
        status: None,
        genres: vec![],
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: field(&doc, "main .taxo-description")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 1 {
        return Err(BAD.into());
    }
    let doc = page(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    if path.starts_with("serie/") {
        for entry in doc.select("main a.ep-container")? {
            if shown(&entry)? {
                chapters.push(chapter(
                    path,
                    &href(&entry)?,
                    &need(&entry, ".texto")?,
                    None,
                )?);
            }
        }
        chapters.reverse();
    } else {
        chapters.push(chapter(path, path, &comic(&doc)?, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    gallery(
        &page(&url)?,
        &url,
        if id.starts_with("webtoon/") {
            "main img.webtoon-item"
        } else {
            "main img"
        },
        "src",
    )
}
