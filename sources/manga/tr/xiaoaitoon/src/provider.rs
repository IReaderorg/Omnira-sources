use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En Çok Okunan", "views"),
        ("Son Güncellenen", "latest"),
        ("Yeni", "new-manga"),
        ("Popüler", "trending"),
        ("A-Z", "alphabet"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, _: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let canonical = q.replacen("https://www.xiaoaitoon.org.tr/", &format!("{SITE}/"), 1);
    let url = if canonical.starts_with(&format!("{SITE}/")) {
        let path = local_path(&canonical)?;
        if path.starts_with("manga/") && path != "manga/" {
            let slug = path.split('/').nth(1).ok_or(BAD)?;
            let path = format!("manga/{slug}/");
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
        if !matches!(
            path.split('/').next(),
            Some("manga-genre" | "manga-author" | "manga-artist" | "manga")
        ) {
            return Err(DENIED.into());
        }
        format!("{SITE}/{path}")
    } else if !q.is_empty() {
        format!("{SITE}/?s={}&post_type=wp-manga", encode(q.trim()))
    } else {
        let order = if mode == "latest" {
            "latest"
        } else {
            SORT.selected(filters)?.unwrap_or("views")
        };
        format!("{SITE}/manga/?m_orderby={order}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select("a.release-card")? {
        let title = field(&a, ".release-title")?.ok_or(BAD)?;
        if title.ends_with("[Novel]") {
            continue;
        }
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &title,
            attr(&a, ".cover img", "src")?.as_deref(),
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
    if field(&doc, ".series-format")?.as_deref() == Some("Web Novel") {
        return Err(UNSUPPORTED.into());
    }
    let mut people = vec![];
    for row in doc.select(".series-creator")? {
        if field(&row, ".lbl")?.as_deref() == Some("Yazar/Çizer") {
            people.extend(row.select("a")?.iter().map(|el| el.text()));
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.series-title")?.ok_or(BAD)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: field(&doc, ".series-stats .st-item")?,
        genres: doc
            .select(".series-genres a.genre-tag")?
            .iter()
            .map(|a| a.text().trim_start_matches('#').to_owned())
            .collect(),
        description: field(&doc, ".series-summary .summary-text")?,
        cover_url: cover(attr(&doc, ".series-cover img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    if field(&doc, ".series-format")?.as_deref() == Some("Web Novel") {
        return Err(UNSUPPORTED.into());
    }
    let mut chapters = vec![];
    for a in doc.select("ul.chapter-list li > a")? {
        if a.select_first(".ch-lock")?.is_some() {
            continue;
        }
        chapters.push(chapter(
            path,
            &href(&a)?,
            &field(&a, ".ch-name")?.ok_or(BAD)?,
            None,
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#pages img.wp-manga-chapter-img", &["src"], false)
}
