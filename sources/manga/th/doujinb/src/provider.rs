use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn id(path: &str) -> ResultOf<&str> {
    decimal(
        path.strip_prefix("manga/")
            .and_then(|s| s.strip_suffix('/'))
            .ok_or(DENIED)?,
    )
}

pub fn validate(path: &str) -> ResultOf<()> {
    id(path).map(|_| ())
}

fn section(n: u32) -> ResultOf<BookPage> {
    let route = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let doc = document(&format!("{SITE}/category/31/{route}"))?;
    let mut books = vec![];
    for a in doc.select(".manga-grid a[href*='/manga/']")? {
        let path = format!("{}/", href(&a)?.trim_end_matches('/'));
        validate(&path)?;
        books.push(book(
            &path,
            &field(&a, ".manga-title")?.ok_or(BAD)?,
            attr(&a, "img.cover-img", "src")?.as_deref(),
        )?);
    }
    let more = field(&doc, ".ms-pg-select option[selected]")?
        .and_then(|s| {
            let mut values = s
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty());
            let current = values.next()?.parse::<u32>().ok()?;
            let last = values.next()?.parse::<u32>().ok()?;
            Some(current == n && current < last)
        })
        .unwrap_or(false);
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn normalized(s: &str) -> String {
    s.replace(['‘', '’'], "'").to_lowercase()
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let number = decimal(raw.split(['/', '?']).next().ok_or(DENIED)?)?;
        return Ok(one_book(details(&format!("manga/{number}/"))?));
    }
    if q.is_empty() {
        return section(n);
    }
    let search = normalized(q);
    let words: Vec<_> = search.split_whitespace().collect();
    let start = (n - 1) as usize * 24;
    let mut matched = 0;
    let mut books = vec![];
    // Respect no-store. Never rewrite cache headers or search other sections.
    for page in 1..=8 {
        let batch = section(page)?;
        for item in batch.books {
            let title = normalized(&item.title);
            if words.iter().all(|word| title.contains(*word)) {
                if matched >= start {
                    if books.len() == 24 {
                        return Ok(BookPage {
                            books,
                            has_next_page: true,
                        });
                    }
                    books.push(item);
                }
                matched += 1;
            }
        }
        if !batch.has_next_page {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
    }
    Err(LIMIT.into())
}

fn series(path: &str) -> ResultOf<Value> {
    let number = id(path)?;
    let mut data = xhr_json(&format!("{SITE}/api/manga.php?action=manga&id={number}"))?;
    let item = data["data"].take();
    let tags = array(&item["tags"])?;
    if item["id"].as_u64().ok_or(BAD)?.to_string() != number
        || !tags
            .iter()
            .any(|t| t["type"] == "category" && t["name"] == "มังฮวา")
        || tags.iter().any(|t| {
            matches!(
                t["name"].as_str(),
                None | Some("โล" | "โซ" | "โลลิ" | "โชตะ" | "โซตะ" | "นักเรียน")
            )
        })
    {
        return Err(DENIED.into());
    }
    Ok(item)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = vec![];
    let mut status = None;
    for tag in array(&row["tags"])? {
        let name = required(&tag["name"])?;
        if name == "จบแล้ว" || (name == "ยังไม่จบ" && status.is_none())
        {
            status = Some(name.into());
        } else if tag["type"] == "genre" && name != "ยังไม่จบ" {
            genres.push(name.into());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: None,
        cover_url: cover(row["cover_url"].as_str()),
        status,
        genres,
        description: row["story"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let row = series(path)?;
    let mut chapters = vec![];
    if !row["chapters"].is_null() {
        for item in array(&row["chapters"])?.iter().rev() {
            let number = item["id"].as_u64().ok_or(BAD)?.to_string();
            chapters.push(chapter(
                path,
                decimal(&number)?,
                required(&item["title"])?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let response = xhr_json(&format!(
        "{SITE}/api/manga.php?action=pages&chapter_id={}",
        decimal(id)?
    ))?;
    let mut urls = vec![];
    for page in array(&response["data"])? {
        urls.push(image(SITE, required(&page["url"])?)?);
    }
    Ok(Images::Direct(urls))
}
