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

pub fn validate(path: &str) -> ResultOf<()> {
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

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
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
        return Ok(one_book(details(&format!("{PREFIX}{id}"))?));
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
        validate(&path)?;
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

pub fn details(path: &str) -> ResultOf<BookDetails> {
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

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for link in page(path)?.select("a.chapter-row")? {
            let url = image(SITE, &link.attr("href").ok_or(BAD)?)?;
            let id = url.strip_prefix(&format!("{SITE}/")).ok_or(DENIED)?;
            local_path(&url)?;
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

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("img[data-reader-image]")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
