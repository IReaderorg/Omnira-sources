//! Keiyoushi SoloManga.kt and the six site overrides. Apache-2.0.
use crate::{LINKS, ORIGINS, SITE, TITLE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path == "series" {
        Ok(())
    } else {
        Err(DENIED.into())
    }
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1
        && (TITLE.to_lowercase().contains(&q.to_lowercase()) || q.starts_with(&format!("{SITE}/")))
    {
        books.push(book("series", TITLE, None)?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/"))?;
    let src = doc
        .select_first("meta[property='og:image']")?
        .and_then(|el| el.attr("content"));
    let mut data = BookDetails {
        key: format!("{SITE}/{path}"),
        title: TITLE.into(),
        cover_url: cover(src.as_deref()),
        description: doc
            .select_first("meta[property='og:description']")?
            .and_then(|el| el.attr("content")),
        genres: vec![],
        status: None,
        author: None,
    };
    match TITLE {
        "One Punch Man" => {
            data.author = Some("ONE · Murata Yusuke".into());
            data.status = Some("Ongoing".into());
            data.genres = ["Action", "Comedy", "Superhero", "Seinen"]
                .map(String::from)
                .to_vec();
        }
        "The Exiled Heavy Knight" => {
            let mut lines = vec![];
            for p in doc.select(".right-content > p.wp-block-paragraph")? {
                if p.select_first("strong")?.is_none() {
                    lines.push(p.text());
                }
            }
            data.description = Some(lines.join("\n\n"));
        }
        _ => {}
    }
    Ok(data)
}

fn number(path: &str, name: &str) -> Option<f32> {
    let after = |tag: &str| {
        name.split_once(tag)?
            .1
            .trim_start()
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()?
            .trim_end_matches('.')
            .parse::<f32>()
            .ok()
    };
    if TITLE == "Maid Sama"
        && let Some(extra) = after("Oneshot Special ")
    {
        return Some(86.0 + extra / 100.0);
    }
    if TITLE == "Kaiji"
        && let Some((arc, num)) = path
            .trim_end_matches('/')
            .strip_prefix("manga/")?
            .rsplit_once("-chapter-")
    {
        let number = num.parse::<f32>().ok()?;
        let offset = match arc {
            "tobaku-mokushiroku-kaiji" => 0.0,
            "tobaku-hakairoku-kaiji" => 38.0,
            "tobaku-datenroku-kaiji" => 172.0,
            "kaiji" => 303.0,
            _ => return None,
        };
        return Some(if number == 0.0 { 0.0 } else { number + offset });
    }
    after("Chapter ")
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/"))?;
        for link in doc.select(LINKS)? {
            let url = image(SITE, &link.attr("href").ok_or(BAD)?)?;
            let id = url
                .strip_prefix(SITE)
                .and_then(|s| s.strip_prefix('/'))
                .ok_or(DENIED)?;
            let title = if TITLE == "The Exiled Heavy Knight" {
                link.select_first("span")?.ok_or(BAD)?.text()
            } else {
                link.text()
            };
            chapters.push(chapter(path, id, &title, number(id, &title))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let domain = SITE.split_once('.').ok_or(BAD)?.1;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for el in doc.select(".entry-content img, .post-single-content img")? {
        let lazy = ["data-src", "data-lazy-src"]
            .iter()
            .find_map(|k| el.attr(k).filter(|s| !s.trim().is_empty()));
        let src = lazy
            .or_else(|| {
                let set = el.attr("srcset")?;
                Some(
                    set.split(',')
                        .next()?
                        .split_whitespace()
                        .next()?
                        .to_string(),
                )
            })
            .or_else(|| el.attr("src"));
        let Some(raw) = src else { continue };
        if raw.starts_with("data:") || raw.contains("cropped-") {
            continue;
        }
        let url = image(SITE, &raw)?;
        let site = origin(&url)?;
        if (ORIGINS.contains(&site)
            || site.ends_with(&format!(".{domain}"))
            || site == format!("https://{domain}")
            || site.ends_with(".bp.blogspot.com"))
            && seen.insert(url.clone())
        {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}
