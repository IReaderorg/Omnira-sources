use crate::{COVERS, PAGES, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[("인기", "popular"), ("최신", "lastest")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "genre".into(),
            label: "장르".into(),
        },
        SORT.definition(),
    ]
}

fn token(id: &str) -> ResultOf<&str> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn episode(path: &str) -> ResultOf<&str> {
    token(path.strip_prefix("episode/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    episode(path).map(|_| ())
}

fn selected_genre(filters: &[FilterValue]) -> ResultOf<usize> {
    let genre = filter_text(filters, "genre");
    if genre.is_empty() {
        return Ok(0);
    }
    let doc = document(&format!("{SITE}/lastest"))?;
    doc.select(".typeSwitch button")?
        .iter()
        .position(|button| button.text() == genre)
        .ok_or_else(|| UNSUPPORTED.into())
}

fn chapter_data(id: &str) -> ResultOf<Value> {
    let mut response = xhr_json(&format!("{SITE}/api/detail/{}", token(id)?))?;
    if !response["data"].is_object() {
        return Err("source.removed".into());
    }
    Ok(response["data"].take())
}

fn linked(query: &str) -> ResultOf<Option<BookPage>> {
    let Some(route) = [SITE, "https://cookmana11.com", "https://cookmana13.com"]
        .iter()
        .find_map(|host| query.strip_prefix(*host).and_then(|s| s.strip_prefix('/')))
    else {
        return Ok(None);
    };
    let route = route.split(['?', '#']).next().ok_or(DENIED)?;
    let path = if let Some(id) = route.strip_prefix("detail/") {
        let data = chapter_data(id)?;
        format!("episode/{}", token(required(&data["parentId"])?)?)
    } else {
        validate(route)?;
        route.to_owned()
    };
    Ok(Some(one_book(details(&path)?)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if n == 1
        && let Some(page) = linked(q)?
    {
        return Ok(page);
    }
    let mut books = vec![];
    let query = !q.is_empty();
    let url = if query {
        format!(
            "{SITE}/api/search?key={}&page={n}&pageSize=30",
            encode_query_component(q)
        )
    } else {
        let (sort, genre) = match mode {
            "latest" => ("lastest", 0),
            "popular" => ("popular", 0),
            _ => (
                SORT.selected(filters)?.unwrap_or("popular"),
                selected_genre(filters)?,
            ),
        };
        format!("{SITE}/api/{sort}/list?page={n}&type={genre}&pageSize=102")
    };
    let data = xhr_json(&url)?;
    let (rows, has_next_page) = if query {
        (
            &data["data"]["list"],
            u64::from(n) * 30 < data["data"]["total"].as_u64().ok_or(BAD)?,
        )
    } else {
        (
            &data["data"],
            u64::from(n) < data["last_page"].as_u64().ok_or(BAD)?,
        )
    };
    for row in array(rows)? {
        let id = token(required(&row["id"])?)?;
        let src = if query {
            Some(format!("{COVERS}/data/toon_category/{id}.webp"))
        } else {
            row["src"].as_str().map(str::trim).map(str::to_owned)
        };
        let mut item = book(
            &format!("episode/{id}"),
            required(&row["title"])?,
            src.as_deref(),
        )?;
        item.author = row["author"].as_str().map(str::to_owned);
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn background(style: &str) -> Option<&str> {
    let value = style.split_once("url(")?.1.split_once(')')?.0.trim();
    let unquoted = match value.as_bytes().first()? {
        b'\'' => value.strip_prefix('\'')?.strip_suffix('\'')?,
        b'"' => value.strip_prefix('"')?.strip_suffix('"')?,
        _ => value,
    };
    Some(unquoted.trim())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let style = attr(&doc, ".dt-mn-bgimg", "style")?.unwrap_or_default();
    let src = background(&style);
    let genres = doc
        .select("a[href^='/lastest?type=']")?
        .iter()
        .map(|a| a.text().trim_start_matches('#').to_owned())
        .collect();
    Ok(BookDetails {
        key,
        title: field(&doc, ".dt-left-tt h1")?.ok_or(BAD)?,
        author: field(&doc, "a[href^='/author']")?,
        description: field(&doc, ".detail-title2 p")?,
        cover_url: cover(src),
        genres,
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let parent = episode(path)?;
    let title = details(path)?.title;
    let url = format!("{SITE}/api/episode/list/{parent}?page={n}&order=desc&pageSize=2000");
    let index = xhr_json(&url)?;
    let mut chapters = vec![];
    for row in array(&index["data"])? {
        let label = required(&row["title"])?;
        let short = label
            .strip_prefix(&title)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(label);
        chapters.push(chapter(path, token(required(&row["id"])?)?, short, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: u64::from(n) < index["last_page"].as_u64().ok_or(BAD)?,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let row = chapter_data(id)?;
    if let Some(parent) = row["parentId"].as_str()
        && parent != episode(path)?
    {
        return Err(DENIED.into());
    }
    let folder = required(&row["folder3"])?;
    let mut urls = vec![];
    for raw in required(&row["urls"])?
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let file = raw.rsplit('/').next().ok_or(BAD)?;
        let route = format!("kr{folder}/{file}");
        if local_path(&route)? != route || file.is_empty() {
            return Err(DENIED.into());
        }
        urls.push(format!("{PAGES}/{route}"));
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_and_bare_backgrounds() {
        for value in ["url('/a')", "url( \"/a\" )", "background:url(/a)"] {
            assert_eq!(background(value), Some("/a"));
        }
        assert_eq!(background("url('/a)"), None);
    }
}
