use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Populer", "popular"),
        ("Terbaru", "newest"),
        ("Terlama", "oldest"),
        ("Judul A-Z", "title_asc"),
        ("Judul Z-A", "title_desc"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Semua", ""),
        ("Adventure", "Adventure"),
        ("Comedy", "Comedy"),
        ("Drama", "Drama"),
        ("Ecchi", "Ecchi"),
        ("Fantasy", "Fantasy"),
        ("Magic", "Magic"),
        ("Romance", "Romance"),
        ("School", "School"),
        ("Slice of Life", "Slice of Life"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Format",
    options: &[
        ("Semua", ""),
        ("Light Novel", "Light Novel"),
        ("Manga", "Manga"),
        ("Web Novel", "Web Novel"),
    ],
};
const PROJECT: Select<'static> = Select {
    id: "project",
    label: "Project",
    options: &[
        ("Semua", ""),
        ("Continued", "continued"),
        ("Completed", "completed"),
        ("Dropped", "dropped"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        GENRE.definition(),
        TYPE.definition(),
        PROJECT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "author".into(),
            label: "Author".into(),
        },
        FilterDef::Text {
            id: "artist".into(),
            label: "Artist".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if let Some(raw) = [SITE, "https://pramramadhan.my.id"]
        .iter()
        .find_map(|site| q.strip_prefix(*site)?.strip_prefix("/series/"))
    {
        let path = format!("series/{}", raw.split(['/', '?']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/search.php?");
    if mode == "search" {
        url.push_str(&format!(
            "q={}&page=1&sort={}",
            encode(q),
            SORT.selected(filters)?.unwrap_or("popular")
        ));
        for def in [GENRE, TYPE, PROJECT, STATUS] {
            if let Some(value) = def.selected(filters)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{}={}", def.id, encode(value)));
            }
        }
        for key in ["author", "artist"] {
            let value = filter_text(filters, key);
            if !value.is_empty() {
                url.push_str(&format!("&{key}={}", encode(value)));
            }
        }
    } else {
        let sort = if mode == "latest" {
            "newest"
        } else {
            "popular"
        };
        url.push_str(&format!("sort={sort}&page=1"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select("a.result-card")? {
        let Some(title) = field(&a, "div.result-title")? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &title,
            attr(&a, "div.result-cover img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut genres = vec![];
    let mut status = None;
    for row in doc.select(".tag-row")? {
        let label = field(&row, ".tag-label")?.unwrap_or_default();
        if label.contains("Author") {
            author = field(&row, ".tag-pill")?;
        }
        if label.contains("Status") {
            status = field(&row, ".tag-pill")?;
        }
        if label.contains("Genre") {
            genres.extend(row.select(".tag-list a.tag-pill")?.iter().map(Node::text));
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.series-title")?.ok_or(BAD)?,
        status,
        author,
        genres,
        description: field(&doc, "p.series-desc")?,
        cover_url: cover(attr(&doc, "div.series-cover img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "div.chapter-grid a.chapter-card", |a| {
        let mut title = field(a, "div.chapter-title")?.ok_or(BAD)?;
        if let Some(sub) = field(a, "div.chapter-sub")? {
            title.push_str(&format!(" - {sub}"));
        }
        Ok(title)
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div.reader-container img.page", &["src"], false)
}
