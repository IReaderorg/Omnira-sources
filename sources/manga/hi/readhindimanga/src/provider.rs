use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Library Order", "popular"),
        ("Highest Rating", "highest_rated"),
        ("Most Chapters", "chapters"),
        ("Recently Synced", "latest"),
        ("Title A-Z", "az"),
        ("Title Z-A", "za"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[("All", ""), ("Manhwa", "manhwa"), ("Manhua", "manhua")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")?;
    work_path(&path[6..], "")
}

fn thumbnail(path: &str) -> String {
    format!("{SITE}/api/vault/stream/cover/{}", &path[6..])
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut args = vec![];
    if mode == "latest" {
        args.push("sort=latest".into());
    } else if mode == "search" {
        if let Some(url) = q.strip_prefix(&format!("{SITE}/manga/")) {
            let pieces: Vec<_> = url.split('/').collect();
            if let [slug] | [slug, "chapter", _] = pieces.as_slice() {
                let path = format!("manga/{slug}");
                validate(&path)?;
                return Ok(one_book(details(&path)?));
            }
            return Err(DENIED.into());
        }
        if !q.is_empty() {
            args.push(format!("q={}", encode_query_component(q)));
        }
        args.push(format!(
            "sort={}",
            SORT.selected(filters)?.unwrap_or("popular")
        ));
        for (name, value) in [
            ("type", TYPE.selected(filters)?),
            ("status", STATUS.selected(filters)?),
        ] {
            if let Some(v) = value.filter(|s| !s.is_empty()) {
                args.push(format!("{name}={v}"));
            }
        }
        let genre = filter_text(filters, "genre").to_lowercase();
        if !genre.is_empty() {
            args.push(format!("genre={}", encode_query_component(&genre)));
        }
    }
    let mut url = format!("{SITE}/browse");
    if !args.is_empty() {
        url.push('?');
        url.push_str(&args.join("&"));
    }
    for card in document(&url)?.select("a[href^='/manga/']")? {
        if let Some(title) = field(&card, "h3")? {
            let path = href(&card)?;
            validate(&path)?;
            books.push(book(&path, &title, Some(&thumbnail(&path)))?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn strings(value: &Value) -> ResultOf<Vec<String>> {
    if value.is_null() {
        return Ok(vec![]);
    }
    array(value)?
        .iter()
        .map(|item| required(item).map(str::to_owned))
        .collect()
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let props = next::props(&document(&key)?, |obj| {
        obj["manga"].is_object() && obj.get("firstChapter").is_some()
    })?;
    let data = &props["manga"];
    if required(&data["slug"])? != &path[6..] {
        return Err(BAD.into());
    }
    let mut credits = strings(&data["authors"])?;
    credits.extend(strings(&data["artists"])?);
    let mut names = vec![];
    for text in &credits {
        for name in text
            .lines()
            .map(|s| s.trim().trim_matches(','))
            .filter(|s| !s.is_empty())
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let mut genres = strings(&data["genres"])?;
    genres.retain(|g| !matches!(g.to_lowercase().as_str(), "manga" | "manhwa" | "manhua"));
    let mut text = strings_or_empty(&data["description"]);
    if let Some(alt) = data["altTitle"].as_str() {
        text.extend(
            alt.split(" / ")
                .map(|s| s.trim_start_matches('?').trim().to_owned()),
        );
    }
    if let Some(year) = data["year"].as_u64() {
        text.push(year.to_string());
    }
    text.extend(strings_or_empty(&data["type"]));
    Ok(BookDetails {
        key,
        title: required(&data["title"])?.into(),
        author: (!names.is_empty()).then(|| names.join(", ")),
        description: (!text.is_empty()).then(|| text.join("\n\n")),
        genres,
        cover_url: Some(thumbnail(path)),
        status: data["status"].as_str().map(str::to_owned),
    })
}

fn strings_or_empty(v: &Value) -> Vec<String> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .into_iter()
        .collect()
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{SITE}/api/vault/{path}"))?;
        for item in array(&data["data"]["chapters"])?.iter().rev() {
            let id = required(&item["id"])?;
            work_path(id, "")?;
            chapters.push(chapter(
                path,
                id,
                required(&item["title"])?,
                item["number"].as_f64().map(|v| v as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/chapter/{id}"))?;
    let props = next::props(&doc, |obj| obj["initialData"]["pages"].is_array())?;
    let mut urls = vec![];
    for page in array(&props["initialData"]["pages"])? {
        let src = required(page)?;
        if !src.starts_with('/') && !src.starts_with("https://") {
            return Err(BAD.into());
        }
        urls.push(image(SITE, src)?);
    }
    Ok(Images::Direct(urls))
}
