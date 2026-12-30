//! Mangalix.kt, Filters.kt and Dto.kt. See NOTICE.
use crate::{SITE, reader::*};
use std::collections::BTreeSet;

#[path = "catalog.rs"]
mod index;

fn token(text: &str) -> ResultOf<&str> {
    if text.is_empty()
        || text.len() > 88
        || !text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    {
        return Err(DENIED.into());
    }
    Ok(text)
}

fn slug(work: &str) -> ResultOf<&str> {
    token(work.strip_prefix("manga/").ok_or(DENIED)?)
}

pub fn validate(work: &str) -> ResultOf<()> {
    slug(work).map(|_| ())
}

pub fn filters() -> Vec<FilterDef> {
    [
        (
            "status",
            "Status",
            &["All", "Ongoing", "Completed", "Hiatus"][..],
        ),
        (
            "sort",
            "Sort by",
            &[
                "Default",
                "Latest Update",
                "Release Year",
                "Rating",
                "Title",
            ][..],
        ),
        ("order", "Order", &["Descending", "Ascending"][..]),
        (
            "genre",
            "Genre",
            &[
                "All",
                "4-Koma",
                "Action",
                "Adventure",
                "Comedy",
                "Dark Fantasy",
                "Drama",
                "Ecchi",
                "Family",
                "Fantasy",
                "Harem",
                "Historical",
                "Horror",
                "Isekai",
                "Magic",
                "Manhwa",
                "Martial Arts",
                "Mature",
                "Mecha",
                "Military",
                "Murim",
                "Mystery",
                "Parody",
                "Psychological",
                "Regression",
                "Reincarnation",
                "Romance",
                "School Life",
                "Sci-Fi",
                "Seinen",
                "Shoujo",
                "Shounen",
                "Slice of Life",
                "Sports",
                "Supernatural",
                "Survival",
                "System",
                "Thriller",
                "Tragedy",
                "Vampire",
                "Webtoon",
            ][..],
        ),
    ]
    .into_iter()
    .map(|(key, label, options)| FilterDef::Select {
        id: key.into(),
        label: label.into(),
        options: options.iter().map(|s| (*s).to_owned()).collect(),
    })
    .collect()
}

fn status(row: &Value) -> &'static str {
    match row["status"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "ongoing" | "publishing" | "releasing" | "active" => "Ongoing",
        "completed" | "complete" | "finished" => "Completed",
        "paused" | "hiatus" | "on-hiatus" | "on hiatus" => "Hiatus",
        "cancelled" | "canceled" | "axed" | "discontinued" => "Cancelled",
        "dropped" => "Dropped",
        _ => "Unknown",
    }
}

fn date(raw: &Value) -> Option<i64> {
    let text = raw.as_str()?;
    if text.len() == 10 {
        mihon_illustrated::time::timestamp(&format!("{text}T00:00:00Z"))
    } else {
        mihon_illustrated::time::timestamp(text)
    }
}

fn normalized(label: &str) -> String {
    let value = label
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect::<String>();
    match value.as_str() {
        "school" => "schoollife".into(),
        "shojo" => "shoujo".into(),
        "shonen" => "shounen".into(),
        "webtoons" => "webtoon".into(),
        _ => value,
    }
}

fn details_row(row: &Value) -> ResultOf<BookDetails> {
    let slug = token(required(&row["slug"])?)?;
    let mut genres = vec![];
    for genre in array(&row["genres"])? {
        genres.push(required(genre)?.to_owned());
        if genres.len() > 128 {
            return Err(LIMIT.into());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/manga/{slug}"),
        title: required(&row["title"])?.into(),
        author: row["author"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        cover_url: cover(
            row["coverImage"]
                .as_str()
                .filter(|v| !v.contains(['?', '#'])),
        ),
        genres,
        status: Some(status(row).to_owned()),
    })
}

pub fn catalog(mode: &str, query: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let ordering = if mode == "latest" {
        "Latest Update"
    } else {
        filter_text(filters, "sort")
    };
    let state = filter_text(filters, "status");
    let genre = normalized(filter_text(filters, "genre"));
    let query = query.to_lowercase();
    let mut catalog = vec![];
    let mut unique = BTreeSet::new();
    for row in index::catalog()? {
        let details = details_row(&row)?;
        if !unique.insert(details.key.clone())
            || (!matches!(state, "" | "All") && status(&row) != state)
        {
            continue;
        }
        if !matches!(genre.as_str(), "" | "all")
            && !details.genres.iter().any(|name| normalized(name) == genre)
        {
            continue;
        }
        let fields = format!(
            "{} {} {}",
            details.title,
            details.author.as_deref().unwrap_or_default(),
            required(&row["slug"])?
        )
        .to_lowercase();
        if !query.split_whitespace().all(|s| fields.contains(s)) {
            continue;
        }
        let metric = match ordering {
            "Latest Update" => {
                date(&row["latestChapter"]["releaseDate"]).unwrap_or_default() as f64
            }
            "Release Year" => row["releaseYear"].as_f64().unwrap_or_default(),
            "Rating" => row["rating"].as_f64().unwrap_or_default(),
            _ => 0.0,
        };
        catalog.push((
            metric,
            BookItem {
                key: details.key,
                title: details.title,
                author: details.author,
                cover_url: details.cover_url,
            },
        ));
    }
    if ordering == "Title" {
        catalog.sort_by_cached_key(|(_, b)| std::cmp::Reverse(b.title.to_lowercase()));
    } else if !matches!(ordering, "Default" | "") {
        catalog.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    if filter_text(filters, "order") == "Ascending" {
        catalog.reverse();
    }
    let start = (n - 1) as usize * 50;
    Ok(BookPage {
        has_next_page: catalog.len() > start + 50,
        books: catalog
            .into_iter()
            .skip(start)
            .take(50)
            .map(|(_, row)| row)
            .collect(),
    })
}

pub fn details(work: &str) -> ResultOf<BookDetails> {
    let slug = slug(work)?;
    let rows = index::catalog()?;
    let row = rows
        .iter()
        .find(|r| r["slug"].as_str() == Some(slug))
        .ok_or("source.removed")?;
    details_row(row)
}

pub fn chapters(work: &str, n: u32) -> ResultOf<Index> {
    let slug = slug(work)?;
    let Value::Array(rows) = xhr_json(&format!("{SITE}/chapters/{slug}.json"))? else {
        return Err(BAD.into());
    };
    if rows.len() > 4096 {
        return Err(LIMIT.into());
    }
    let mut chapters = vec![];
    let mut images = serde_json::Map::new();
    if n == 1 {
        for mut row in rows {
            let id = token(required(&row["id"])?)?;
            let number = row["number"]
                .as_f64()
                .filter(|&v| v.abs() < 1_000_000.0)
                .ok_or(BAD)?;
            let key = format!("{id}/{number}");
            let label = row["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Chapter {number}"));
            let mut entry = chapter(work, &key, &label, Some(number as f32))?;
            entry.date_upload = date(&row["releaseDate"]);
            // The API binds id *and* number. Do not let duplicate variants
            // exchange page lists or later overwrite a previously selected ID.
            let links = row.get_mut("pages").ok_or(BAD)?.take();
            if let Some(existing) = images.get(&key) {
                if existing != &links {
                    return Err(BAD.into());
                }
                continue;
            }
            images.insert(key, links);
            chapters.push(entry);
        }
    }
    let publication = Publication {
        current_index: Some(Value::Object(images)),
        ..Publication::default()
    };
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

const ALIASES: [(&str, &str); 6] = [
    ("$TEMP", "https://temp.compsci88.com"),
    ("$HOT", "https://scans-hot.planeptune.us"),
    ("$LST", "https://scans.lastation.us"),
    ("$LOW", "https://official.lowee.us"),
    ("$MFK", "https://images.mangafreak.me"),
    ("/cdn-readmanga", "https://cdn.readmanga.cc"),
];

fn page(raw: &str) -> ResultOf<String> {
    if raw.contains(['?', '#', '%', '\\']) {
        return Err(DENIED.into());
    }
    for (alias, host) in ALIASES {
        if let Some(path) = raw.strip_prefix(alias) {
            if !path.starts_with('/') || path.starts_with("//") {
                return Err(DENIED.into());
            }
            return Ok(format!("{host}{path}"));
        }
    }
    if raw.starts_with('$') {
        return Err(DENIED.into());
    }
    let url = image(SITE, raw)?;
    let origin = origin(&url)?;
    if origin != SITE && !ALIASES.iter().any(|(_, site)| *site == origin) {
        return Err(DENIED.into());
    }
    Ok(url)
}

pub fn images(work: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let links = array(work.index()?.get(id).ok_or(DENIED)?)?;
    if links.is_empty() || links.len() > 1024 {
        return Err(BAD.into());
    }
    // Aliases name candidate URLs. No external origin is preapproved here.
    links
        .iter()
        .map(|s| page(required(s)?))
        .collect::<ResultOf<_>>()
        .map(Images::Direct)
}
