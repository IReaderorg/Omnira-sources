//! Keiyoushi Renascans.kt, public chapters only. Keep chapter IDs stable
//! across temporary image assignments. Reopening requests a fresh page list.
use crate::{SITE, reader::*};
use omnira_source_sdk::{
    host::http, simple::encode_query_component as encode, templates::catalog::Select,
};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Popular", "popular"),
        ("Latest update", "newest"),
        ("A - Z", "title"),
        ("Most chapters", "chapters"),
    ],
};
const AVAILABILITY: Select<'static> = Select {
    id: "availability",
    label: "Availability",
    options: &[
        ("Any", ""),
        ("On sale", "on_sale"),
        ("Full price", "full_price"),
    ],
};
const TEXT: &[(&str, &str)] = &[
    ("genres", "Genres"),
    ("exclude_genres", "Exclude genres"),
    ("min_chapters", "Minimum chapters"),
    ("max_chapters", "Maximum chapters"),
    ("created_after", "Added after (YYYY-MM-DD)"),
    ("created_before", "Added before (YYYY-MM-DD)"),
];

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![SORT.definition(), AVAILABILITY.definition()];
    defs.extend(TEXT.iter().map(|(id, name)| FilterDef::Text {
        id: id.to_string(),
        label: name.to_string(),
    }));
    defs
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    if slug.is_empty()
        || slug.len() > 220
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn upload(raw: &str) -> ResultOf<String> {
    if raw.starts_with("https://") || raw.starts_with('/') {
        image(SITE, raw)
    } else {
        image(&format!("{SITE}/uploads"), raw)
    }
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("manga/{}", required(&row["slug"])?);
    validate(&path)?;
    let src = row["cover"].as_str().and_then(|s| upload(s).ok());
    book(&path, required(&row["title"])?, src.as_deref())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let (kind, rest) = raw.split_once('/').ok_or(DENIED)?;
        if !matches!(kind, "manga" | "series") {
            return Err(DENIED.into());
        }
        if n == 1 {
            let path = format!("manga/{}", rest.split('/').next().ok_or(BAD)?);
            validate(&path)?;
            books.push(card(&series(&path)?)?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let offset = (n - 1) * 24;
    let sort = SORT.selected(filters)?.unwrap_or(if mode == "latest" {
        "newest"
    } else {
        "popular"
    });
    let mut url = format!("{SITE}/api/v1/manga?limit=24&offset={offset}&sort={sort}");
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q)));
    }
    for (id, _) in &TEXT[..2] {
        if let Some(f) = filters.iter().find(|f| f.id == *id && !f.value.is_empty()) {
            url.push_str(&format!("&{id}={}", encode(f.value.trim())));
        }
    }
    if let Some(v) = AVAILABILITY.selected(filters)?.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&availability={v}"));
    }
    for (id, _) in &TEXT[2..] {
        if let Some(f) = filters.iter().find(|f| f.id == *id && !f.value.is_empty()) {
            url.push_str(&format!("&{id}={}", encode(f.value.trim())));
        }
    }
    let mut req = HostHttpRequest::get(url);
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let res = http::request(&req)?;
    if res.final_url != req.url || matches!(res.status, 401 | 403) {
        return Err(DENIED.into());
    }
    if res.status == 429 {
        return Err("source.rate_limited".into());
    }
    if res.status != 200 || res.body.len() > 2 * 1024 * 1024 {
        return Err(BAD.into());
    }
    let rows: Value = serde_json::from_str(&res.body).map_err(|_| BAD)?;
    for row in array(&rows)? {
        books.push(card(row)?);
    }
    let total = res
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("x-total-count"))
        .and_then(|(_, v)| v.parse::<usize>().ok());
    let has_next_page = total.map_or(books.len() == 24, |t| offset as usize + books.len() < t);
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let data = json(&format!("{SITE}/api/v1/{path}"))?;
    if format!("manga/{}", required(&data["slug"])?) != path {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let item = card(&data)?;
    let mut genres = vec![];
    if let Some(kind) = data["type"].as_str() {
        genres.push(kind.to_owned());
    }
    if let Some(tags) = data["genres"].as_array() {
        genres.extend(
            tags.iter()
                .filter_map(|tag| tag.as_str().map(str::to_string)),
        );
    }
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: data["author"].as_str().map(str::to_owned),
        description: data["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|el| el.text()),
        status: data["status"].as_str().map(str::to_owned),
        genres,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let data = series(path)?;
        let mut seen = std::collections::BTreeSet::new();
        for row in array(&data["chapters"])?.iter().rev() {
            let id = row["id"].as_u64().ok_or(BAD)?;
            if !seen.insert(id) {
                return Err(DENIED.into());
            }
            if row["is_locked"].as_bool() != Some(false) {
                continue;
            }
            let number = row["chapter_number"].as_f64().ok_or(BAD)?;
            chapters.push(chapter(
                path,
                &id.to_string(),
                &format!("Chapter {number}"),
                Some(number as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = json(&format!("{SITE}/api/v1/chapters/{}", decimal(id)?))?;
    let mut urls = vec![];
    for entry in array(&data["content"])? {
        urls.push(upload(required(entry)?)?);
    }
    Ok(Images::Direct(urls))
}
