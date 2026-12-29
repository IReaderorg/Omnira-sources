use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Тип",
    options: &[
        ("Будь-який тип", ""),
        ("Манґа", "manga"),
        ("Манхва", "manhwa"),
        ("Комікси", "comics"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        FilterDef::Text {
            id: "category".into(),
            label: "Жанри".into(),
        },
        FilterDef::Text {
            id: "exclude_category".into(),
            label: "Виключити жанри".into(),
        },
        FilterDef::Text {
            id: "author".into(),
            label: "Автор".into(),
        },
        FilterDef::Text {
            id: "translated_author".into(),
            label: "Автор перекладу".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn slug(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    let mut parts = path.split('/');
    let first = parts.next().ok_or(BAD)?;
    let mut slug = parts.next().ok_or(BAD)?;
    if first == "manga" && slug == "read" {
        slug = parts.next().ok_or(BAD)?;
    }
    work_path(slug, "")?;
    Ok(slug.into())
}

fn filter_args(filters: &[FilterValue]) -> ResultOf<String> {
    let mut args = String::new();
    if let Some(kind) = TYPE.selected(filters)?.filter(|s| !s.is_empty()) {
        args.push_str(&format!("manga_type={kind}&"));
    }
    if filters.iter().all(|f| f.id == "type" || f.value.is_empty()) {
        return Ok(args);
    }
    let doc = document(&format!("{SITE}/library/"))?;
    for id in [
        "category",
        "exclude_category",
        "author",
        "translated_author",
    ] {
        let selector = match id {
            "author" => ".catalog-filter-select#author option",
            "translated_author" => ".catalog-filter-select#translate_author option",
            _ => ".catalog-filter-genre-name",
        };
        let values = doc.select(selector)?;
        for text in filter_text(filters, id)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let el = values
                .iter()
                .find(|el| el.text() == text)
                .ok_or(UNSUPPORTED)?;
            let value = if id.ends_with("category") {
                el.text()
            } else {
                el.attr("value").ok_or(BAD)?
            };
            args.push_str(&format!("{id}={}&", encode(&value).replace("%20", "+")));
        }
    }
    Ok(args)
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/manga/")) {
        return Ok(one_book(details(&format!("manga/{}", slug(q)?))?));
    }
    let mut args = filter_args(filters)?;
    if !q.is_empty() {
        args.push_str(&format!("q={}&", encode(q)));
    }
    let doc = document(&format!("{SITE}/library/?{args}page={n}"))?;
    let mut books = vec![];
    for a in doc.select(".manga-grid a")? {
        let path = format!("manga/{}", slug(&a.attr("href").ok_or(BAD)?)?);
        books.push(book(
            &path,
            &field(&a, "h3")?.ok_or(BAD)?,
            attr(&a, "img", "src")?.as_deref(),
        )?);
    }
    let more =
        field(&doc, ".pagination .step-links a:last-of-type")?.is_some_and(|s| s.contains(">>"));
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    let mut status = None;
    for row in doc.select(".manga-info p")? {
        if row.text().contains("Жанри") {
            genres.extend(row.select("a")?.iter().map(Node::text));
        } else if row.text().contains("Статус") {
            status = field(&row, "span")?;
        }
    }
    genres.sort_by_key(|s| s.to_lowercase());
    Ok(BookDetails {
        key,
        title: field(&doc, ".manga-info .manga-title")?.ok_or(BAD)?,
        genres,
        status,
        cover_url: cover(attr(&doc, ".preview-image img", "src")?.as_deref()),
        description: field(&doc, ".manga-info .description-section p")?,
        author: field(&doc, ".manga-info .preview-links[itemprop='author'] a")?,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for a in doc.select(".manga-chapters .chapters-list a")?.iter().rev() {
        let id = slug(&a.attr("href").ok_or(BAD)?)?;
        chapters.push(chapter(path, &id, &a.text(), None)?);
    }
    if chapters.is_empty() && doc.select_first(".manga-info .manga-title")?.is_some() {
        chapters.push(chapter(
            path,
            path.strip_prefix("manga/").ok_or(BAD)?,
            "1 розділ",
            Some(1.0),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    work_path(id, "")?;
    let mut pages = std::collections::BTreeMap::new();
    let mut total = None;
    for offset in (0..120).step_by(10) {
        let data = xhr_json(&format!(
            "{SITE}/api/manga-pages/{id}/?offset={offset}&limit=10"
        ))?;
        let count = data["total_pages_count"].as_u64().ok_or(BAD)?;
        if count > 120 {
            return Err(LIMIT.into());
        }
        if count == 0 || total.replace(count).is_some_and(|prev| prev != count) {
            return Err(BAD.into());
        }
        for item in array(&data["items"])? {
            let position = item["page_number"].as_u64().ok_or(BAD)?;
            let src = image(SITE, required(&item["image"])?)?;
            if pages.insert(position, src).is_some() {
                return Err(BAD.into());
            }
        }
        if count <= offset + 10 {
            if pages.len() as u64 != count {
                return Err(BAD.into());
            }
            return Ok(Images::Direct(pages.into_values().collect()));
        }
    }
    Err(LIMIT.into())
}
