use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Latest update", "updated"), ("Newest", "created")],
};
const MODE: Select<'static> = Select {
    id: "mode",
    label: "Audience",
    options: &[("All", "all"), ("General", "general"), ("Adult", "adult")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        MODE.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

const PREFIX: &str = "manga.php?slug=";

fn slug(path: &str) -> ResultOf<&str> {
    let value = path
        .strip_prefix(PREFIX)
        .or_else(|| path.strip_prefix("comik/"))
        .ok_or(DENIED)?
        .trim_end_matches('/');
    work_path(value, "")?;
    Ok(value)
}

fn validate_route(path: &str) -> ResultOf<()> {
    slug(path).map(|_| ())
}

fn genre(name: &str) -> ResultOf<String> {
    let doc = document(&format!("{SITE}/"))?;
    for option in doc.select("select[data-genre-select] option[value]")? {
        let label = option.text();
        let value = option.attr("value").unwrap_or_default();
        let stem = label
            .rsplit_once(" (")
            .map_or(label.as_str(), |(left, _)| left);
        if !value.is_empty() && (stem == name || value == name) {
            return Ok(value);
        }
    }
    Err(UNSUPPORTED.into())
}

fn browse(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let id = if let Some((_, args)) = raw.split_once('?') {
            args.split('&')
                .find_map(|arg| {
                    arg.strip_prefix("slug=")
                        .or_else(|| arg.strip_prefix("manga="))
                })
                .ok_or(BAD)?
        } else {
            slug(raw)?
        };
        work_path(id, "")?;
        return Ok(one_book(work_details(&format!("{PREFIX}{id}"))?));
    }
    let mut books = vec![];
    let url = if mode == "popular" {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        format!("{SITE}/api/manga.php?page=1&limit=1&mode=all")
    } else {
        let filters = if mode == "search" { filters } else { &[] };
        let audience = MODE.selected(filters)?.unwrap_or("all");
        let sort = SORT.selected(filters)?.unwrap_or("updated");
        let mut url = format!("{SITE}/api/manga.php?page={n}&limit=20&mode={audience}&sort={sort}");
        let name = filter_text(filters, "genre");
        if !name.is_empty() {
            url.push_str(&format!("&genre={}", encode(&genre(name)?)));
        }
        if !q.is_empty() {
            url.push_str(&format!("&q={}", encode(q)));
        }
        url
    };
    let data = xhr_json(&url)?;
    let items = if mode == "popular" {
        &data["sections"]["trending"]["all"]
    } else {
        &data["items"]
    };
    for item in array(items)? {
        let path = format!("{PREFIX}{}", required(&item["slug"])?);
        validate_route(&path)?;
        books.push(book(
            &path,
            required(&item["title"])?,
            item["cover"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular" && data["has_more"] == true,
    })
}

fn page(path: &str) -> ResultOf<Node> {
    document(&format!("{SITE}/{PREFIX}{}&order=desc", slug(path)?))
}

fn work_details(path: &str) -> ResultOf<BookDetails> {
    let doc = page(path)?;
    let mut authors = vec![];
    let mut genres: Vec<_> = doc
        .select(".detail-rating-line a")?
        .iter()
        .map(Node::text)
        .collect();
    let mut status = None;
    for item in doc.select(".detail-stat-grid div")? {
        let Some(value) = field(&item, "strong")? else {
            continue;
        };
        match field(&item, "span")?.as_deref() {
            Some("Author" | "Artist") if !authors.contains(&value) => authors.push(value),
            Some("Type") => genres.push(value),
            Some("Status") => status = Some(value),
            _ => {}
        }
    }
    let mut lines = vec![];
    lines.extend(field(&doc, ".synopsis-box p")?);
    lines.extend(field(&doc, ".detail-alt-title")?);
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1")?.ok_or(BAD)?,
        genres,
        status,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(attr(&doc, ".detail-poster img", "src")?.as_deref()),
    })
}

fn chapter_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for link in page(path)?.select("a.chapter-row")? {
            let url = image(SITE, &link.attr("href").ok_or(BAD)?)?;
            let id = url.strip_prefix(&format!("{SITE}/")).ok_or(DENIED)?;
            local_path(&url)?;
            if let Some(args) = id.strip_prefix("read.php?") {
                let mut parents = args.split('&').filter_map(|s| s.strip_prefix("manga="));
                if let Some(parent) = parents.next()
                    && (parent != slug(path)? || parents.next().is_some())
                {
                    return Err(DENIED.into());
                }
            }
            chapters.push(chapter(
                path,
                id,
                &field(&link, "strong")?.ok_or(BAD)?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

fn viewer(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("img[data-reader-image]")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}

// Keep public query URLs for existing ABI 1 entries. New illustrated work
// keys are relative, and only this call's fresh index supplies viewer URLs.
const WORK: &str = "series/";
#[derive(Default)]
pub struct Series;
impl Profile for Series {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}
fn projected(route: &str) -> ResultOf<String> {
    Ok(format!("{WORK}{}", slug(route)?))
}
fn public(key: &str) -> ResultOf<String> {
    if let Some(id) = key.strip_prefix(WORK) {
        work_path(id, "")?;
        if id.ends_with('/') {
            return Err(DENIED.into());
        }
        return Ok(format!("{PREFIX}{id}"));
    }
    validate_route(key)?;
    Ok(key.into())
}
fn episode(route: &str) -> ResultOf<String> {
    let args = route.strip_prefix("read.php?").ok_or(DENIED)?;
    let mut ids = args.split('&').filter_map(|s| s.strip_prefix("chapter="));
    let id = ids.next().ok_or(DENIED)?;
    if ids.next().is_some()
        || id.is_empty()
        || id.len() > 128
        || id.starts_with('.')
        || !id
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b"-_.".contains(&v))
    {
        return Err(DENIED.into());
    }
    Ok(id.into())
}

pub fn validate(key: &str) -> ResultOf<()> {
    public(key).map(drop)
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = browse(mode, q, n, filters)?;
    let prefix = format!("{SITE}/");
    for item in &mut page.books {
        item.key = projected(item.key.strip_prefix(&prefix).ok_or(DENIED)?)?;
    }
    Ok(page)
}
pub fn details(key: &str) -> ResultOf<BookDetails> {
    let mut details = work_details(&public(key)?)?;
    if key.starts_with(WORK) {
        details.key = key.to_owned();
    }
    Ok(details)
}
pub fn chapters(key: &str, n: u32) -> ResultOf<Index> {
    let path = public(key)?;
    let mut index = Index::from(chapter_page(&path, n)?);
    if key.starts_with(WORK) {
        let prefix = format!("{SITE}/{path}/episode/");
        let mut routes = serde_json::Map::new();
        for row in &mut index.page.chapters {
            let route = row.key.strip_prefix(&prefix).ok_or(DENIED)?;
            let id = episode(route)?;
            let entry = format!("{SITE}/{key}/episode/{id}");
            if routes.insert(id, Value::String(route.to_owned())).is_some() {
                return Err(BAD.into());
            }
            row.key = entry;
        }
        index.publication.current_index = Some(Value::Object(routes));
    }
    Ok(index)
}
pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let route = if selected.starts_with(WORK) {
        selected.index()?[id].as_str().ok_or(DENIED)?
    } else {
        id
    };
    viewer(&public(selected)?, route)
}
