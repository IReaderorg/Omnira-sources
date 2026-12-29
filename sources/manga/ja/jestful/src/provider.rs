use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Last updated", "last_update"),
        ("Name", "name"),
        ("Most read", "views"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Order",
    options: &[("Descending", "DESC"), ("Ascending", "ASC")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[("Any", ""), ("Ongoing", "2"), ("Completed", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "include".into(),
            label: "Include genres, comma separated".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Exclude genres, comma separated".into(),
        },
        FilterDef::Text {
            id: "author".into(),
            label: "Author".into(),
        },
        FilterDef::Text {
            id: "group".into(),
            label: "Group".into(),
        },
    ]
}

const GENRES: &[(&str, &str)] = &[
    ("Action", "action"),
    ("Adult", "adult"),
    ("Adventure", "adventure"),
    ("Comedy", "comedy"),
    ("Demons", "demons"),
    ("Drama", "drama"),
    ("Ecchi", "ecchi"),
    ("Fantasy", "fantasy"),
    ("Gender Bender", "gender-bender"),
    ("Harem", "harem"),
    ("Historical", "historical"),
    ("Horror", "horror"),
    ("Isekai", "isekai"),
    ("Josei", "josei"),
    ("Magic", "magic"),
    ("Mature", "mature"),
    ("Mecha", "mecha"),
    ("Mystery", "mystery"),
    ("Psychological", "psychological"),
    ("Romance", "romance"),
    ("School Life", "school-life"),
    ("Sci-fi", "sci-fi"),
    ("Seinen", "seinen"),
    ("Shoujo", "shoujo"),
    ("Shounen", "shounen"),
    ("Shounen Ai", "shounen-ai"),
    ("Slice of Life", "slice-of-life"),
    ("Smut", "smut"),
    ("Sports", "sports"),
    ("Super Power", "super-power"),
    ("Supernatural", "supernatural"),
    ("Tragedy", "tragedy"),
    ("Yaoi", "yaoi"),
    ("Yuri", "yuri"),
];

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with(".html") {
        return Err(DENIED.into());
    }
    work_path(path, "hwms-")
}

fn linked(raw: &str) -> ResultOf<BookPage> {
    let path = local_path(raw)?;
    let series = if let Some(value) = path.strip_prefix("bsaq-") {
        let (slug, suffix) = value.rsplit_once("-chapter-").ok_or(BAD)?;
        let number = suffix.strip_suffix(".html").ok_or(BAD)?;
        if let Some((n, fraction)) = number.split_once('.') {
            decimal(n)?;
            decimal(fraction)?;
        } else {
            decimal(number)?;
        }
        format!("hwms-{slug}.html")
    } else {
        path
    };
    validate(&series)?;
    Ok(one_book(details(&series)?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        return linked(raw);
    }
    let mut url = format!("{SITE}/manga-list.html?");
    if mode == "search" {
        let sort = SORT.selected(filters)?.unwrap_or("last_update");
        let direction = DIRECTION.selected(filters)?.unwrap_or("DESC");
        url.push_str(&format!(
            "name={}&page={n}&sort={sort}&sort_type={direction}",
            encode(q)
        ));
        for id in ["include", "exclude"] {
            for name in filter_text(filters, id)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let (_, genre) = GENRES
                    .iter()
                    .find(|(label, slug)| {
                        name.eq_ignore_ascii_case(label) || name.eq_ignore_ascii_case(slug)
                    })
                    .ok_or(UNSUPPORTED)?;
                url.push_str(&format!("&{id}_genres%5B%5D={genre}"));
            }
        }
        if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&m_status={status}"));
        }
        for key in ["author", "group"] {
            let text = filter_text(filters, key);
            if !text.is_empty() {
                url.push_str(&format!("&{key}={}", encode(text)));
            }
        }
    } else {
        let sort = if mode == "popular" {
            "views"
        } else {
            "last_update"
        };
        url.push_str(&format!("page={n}&sort={sort}&sort_type=DESC"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select("article.manga-update-card")? {
        let path = href(&row.select_first("a.update-cover-link")?.ok_or(BAD)?)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&row, ".update-title a")?.ok_or(BAD)?,
            attr(&row, "img.update-cover-img", "src")?.as_deref(),
        )?);
    }
    let has_next_page = field(&doc, ".library-sort-page-indicator")?.is_some_and(|indicator| {
        indicator
            .strip_prefix("Page ")
            .and_then(|s| s.split_once(" of "))
            .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
            .is_some_and(|(current, max)| current < max)
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut authors = vec![];
    let mut lines = vec![];
    lines.extend(field(&doc, "#synopsis-content")?);
    lines.extend(field(&doc, ".manga-detail-alt")?);
    for row in doc.select(".manga-metadata-grid .meta-row")? {
        let text = row.text();
        let Some((name, value)) = text.split_once(':') else {
            continue;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "author" | "artist" => {
                let value = value.trim().to_owned();
                if !value.is_empty() && !authors.contains(&value) {
                    authors.push(value);
                }
            }
            "magazine" | "released" => lines.push(text),
            _ => {}
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".manga-detail-title")?.ok_or(BAD)?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: field(&doc, ".badge-status")?,
        genres: doc
            .select(".genre-tag-pill")?
            .iter()
            .map(Node::text)
            .collect(),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(attr(&doc, ".manga-detail-poster img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let mut seen = std::collections::BTreeSet::new();
        let doc = document(&format!("{SITE}/{path}"))?;
        for link in doc.select("a.chapter-card-item")? {
            let id = href(&link)?;
            if seen.insert(id.clone()) {
                chapters.push(chapter(
                    path,
                    &id,
                    &field(&link, ".chapter-name-text")?.ok_or(BAD)?,
                    None,
                )?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.reader-img", &["src"], false)
}
