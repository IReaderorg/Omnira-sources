use crate::{SITE, reader::*};

const SPIN: &str = "manga/spin-off-mangaliste";
const SUFFIX: &str = "-mangaliste";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.starts_with("manga/spin-off/") {
        work_path(path, "manga/spin-off/")
    } else if path.ends_with(SUFFIX) {
        work_path(path, "manga/")
    } else {
        Err(DENIED.into())
    }
}

fn data(doc: &Node) -> ResultOf<Value> {
    for script in doc.select("script")? {
        let html = script.outer_html();
        if let Some((_, tail)) = html.split_once("window.__data")
            && let Some(raw) = tail.trim_start().strip_prefix('=')
            && let Some((json, _)) = raw.rsplit_once("</script>")
        {
            return serde_json::from_str(json.trim().trim_end_matches(';')).map_err(|_| BAD.into());
        }
    }
    Err("source.removed".into())
}

fn spin_route(row: &Value) -> ResultOf<String> {
    let route = local_path(required(&row["href"])?)?;
    let slug = route
        .strip_prefix("manga/spin-off/")
        .and_then(|s| s.split('/').next())
        .ok_or(BAD)?;
    Ok(format!("manga/spin-off/{slug}"))
}

fn titles(doc: &Node, index: &Value) -> ResultOf<Vec<BookItem>> {
    let mut books = vec![];
    for a in doc.select("a.dropdown-item[href$='-mangaliste']")? {
        let path = href(&a)?;
        if path == SPIN {
            let rows = array(&index["entries"])?;
            for special in array(&index["specials"])? {
                let id = special["id"].as_u64().ok_or(BAD)?;
                if let Some(row) = rows.iter().find(|r| r["specials_id"].as_u64() == Some(id)) {
                    books.push(book(&spin_route(row)?, required(&special["name"])?, None)?);
                }
            }
        } else if validate(&path).is_ok() {
            books.push(book(&path, &format!("One Piece {}", a.text()), None)?);
        }
    }
    Ok(books)
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        let query = q.to_lowercase();
        let link = [
            SITE,
            "https://onepiece-tube.com",
            "https://www.onepiece-tube.com",
        ]
        .into_iter()
        .find_map(|site| q.strip_prefix(site).and_then(|s| s.strip_prefix("/manga/")))
        .and_then(|path| path.split(['?', '#']).next());
        if q.starts_with("https://") && link.is_none() {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let doc = document(&format!("{SITE}/{SPIN}"))?;
        for item in titles(&doc, &data(&doc)?)? {
            let include = if let Some(link) = link {
                let mut parts = link.split('/').filter(|s| !s.is_empty());
                let list = parts.next().ok_or(DENIED)?.trim_end_matches(SUFFIX);
                if list == "spin-off" {
                    let prefix = format!("{SITE}/manga/spin-off/");
                    item.key
                        .strip_prefix(&prefix)
                        .is_some_and(|s| parts.next().is_none_or(|p| p == s))
                } else {
                    item.key == format!("{SITE}/manga/{list}{SUFFIX}")
                }
            } else {
                item.title.to_lowercase().contains(&query)
            };
            if include {
                books.push(item);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn listing(path: &str) -> ResultOf<(Node, Value)> {
    let route = if path.starts_with("manga/spin-off/") {
        SPIN
    } else {
        path
    };
    let doc = document(&format!("{SITE}/{route}"))?;
    let index = data(&doc)?;
    Ok((doc, index))
}

fn entries<'a>(path: &str, data: &'a Value) -> ResultOf<Vec<&'a Value>> {
    let mut result = vec![];
    for row in array(&data["entries"])? {
        if row["is_available"] != true
            || (path.starts_with("manga/spin-off/") && spin_route(row)? != path)
        {
            continue;
        }
        let route = local_path(required(&row["href"])?)?;
        if !route.starts_with(&format!("{}/", path.trim_end_matches(SUFFIX))) {
            return Err(DENIED.into());
        }
        result.push(row);
    }
    Ok(result)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, index) = listing(path)?;
    let key = format!("{SITE}/{path}");
    let title = if path.starts_with("manga/spin-off/") {
        titles(&doc, &index)?
            .into_iter()
            .find(|b| b.key == key)
            .ok_or(BAD)?
            .title
    } else {
        let menu = doc.select("a.dropdown-item[href$='-mangaliste']")?;
        let item = menu
            .iter()
            .find(|a| href(a).is_ok_and(|s| s == path))
            .ok_or(BAD)?;
        format!("One Piece {}", item.text())
    };
    let category = &index["category"];
    let mut text = vec![];
    if let Some(raw) = category["description"].as_str() {
        let html = raw
            .split('●')
            .find(|s| s.contains(&format!("<b>{title}</b>")))
            .unwrap_or(raw);
        text.push(Node::parse(html)?.text());
    }
    if let Some(first) = category["published"].as_str() {
        text.push(format!("Erstausgabe: {}", first.trim()));
    }
    let mut cover_url = None;
    if let Some(row) = entries(path, &index)?
        .into_iter()
        .min_by_key(|r| r["number"].as_u64())
        && let Some(href) = row["href"].as_str()
        && let Ok(Images::Direct(pages)) = images(path, &local_path(href)?)
    {
        cover_url = cover(pages.first().map(String::as_str));
    }
    let status = doc
        .select("h6 + p")?
        .into_iter()
        .map(|p| p.text())
        .find(|s| s == "laufend");
    Ok(BookDetails {
        key,
        title,
        author: None,
        status,
        genres: vec![],
        cover_url,
        description: (!text.is_empty()).then(|| text.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let (_, index) = listing(path)?;
        for row in entries(path, &index)? {
            let id = local_path(required(&row["href"])?)?;
            let number = row["number"].as_u64().ok_or(BAD)?;
            let name = required(&row["name"])?;
            let mut title = number.to_string();
            if name != "-" {
                title.push_str(&format!(" - {name}"));
            }
            match required(&row["lang"])? {
                "ger" => {}
                "jp" => title.push_str(" (Japanisch)"),
                "eng" => title.push_str(" (Englisch)"),
                lang => title.push_str(&format!(" ({lang})")),
            }
            chapters.push(chapter(path, &id, &title, Some(number as f32))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let reader = data(&document(&format!("{SITE}/{id}"))?)?;
    let mut urls = vec![];
    for row in array(&reader["chapter"]["pages"])? {
        urls.push(image(SITE, required(&row["url"])?)?);
    }
    Ok(Images::Direct(urls))
}
