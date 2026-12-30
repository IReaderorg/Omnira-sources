use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировать по",
    options: &[
        ("Просмотрам", "views"),
        ("Названию (A-Z)", "name"),
        ("Дате добавления", "created_at"),
        ("Дате обновления", "last_chapter_at"),
    ],
};
const DIR: Select<'static> = Select {
    id: "dir",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIR.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры +".into(),
        },
        FilterDef::Text {
            id: "exclude_genres".into(),
            label: "Жанры −".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги +".into(),
        },
        FilterDef::Text {
            id: "exclude_tags".into(),
            label: "Теги −".into(),
        },
        FilterDef::Text {
            id: "min".into(),
            label: "Год от".into(),
        },
        FilterDef::Text {
            id: "max".into(),
            label: "Год до".into(),
        },
        FilterDef::Text {
            id: "types".into(),
            label: "Тип".into(),
        },
        FilterDef::Text {
            id: "status".into(),
            label: "Статус перевода".into(),
        },
        FilterDef::Text {
            id: "manga_status".into(),
            label: "Статус тайтла".into(),
        },
    ]
}

fn script_data(doc: &Node, marker: &str) -> ResultOf<Value> {
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, body)) = html.split_once(marker) else {
            continue;
        };
        return serde_json::Deserializer::from_str(body.trim_start())
            .into_iter::<Value>()
            .next()
            .ok_or(BAD)?
            .map_err(|_| BAD.into());
    }
    Err(BAD.into())
}

fn taxonomy(filters: &Value, category: &str, terms: &str, url: &mut String) -> ResultOf<()> {
    let (name, param) = match category {
        "genres" => ("GENRES", "genres[include][]"),
        "exclude_genres" => ("GENRES", "genres[exclude][]"),
        "tags" => ("TAGS", "tags[include][]"),
        "exclude_tags" => ("TAGS", "tags[exclude][]"),
        "types" => ("TYPES", "types[]"),
        "status" => ("STATUS", "status[]"),
        "manga_status" => ("MANGA_STATUS", "manga_status[]"),
        _ => return Err(UNSUPPORTED.into()),
    };
    let values: Vec<_> = match &filters[name] {
        Value::Object(v) => v.values().collect(),
        Value::Array(v) => v.iter().collect(),
        _ => return Err(BAD.into()),
    };
    for term in terms.split(',').map(str::trim) {
        let id = values
            .iter()
            .find_map(|v| {
                let id = v["id"].as_u64()?;
                (v["name"] == term || id.to_string() == term).then_some(id)
            })
            .ok_or(UNSUPPORTED)?;
        url.push_str(&format!("&{}={id}", encode(param)));
    }
    Ok(())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = raw.split(['/', '?', '#']).next().ok_or(DENIED)?;
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let sort = if mode == "latest" {
        "last_chapter_at"
    } else {
        SORT.selected(filters)?.unwrap_or("views")
    };
    let direction = DIR.selected(filters)?.unwrap_or("desc");
    let mut url = format!("{SITE}/manga-list?sort={sort}&dir={direction}");
    let mut data = None;
    for key in [
        "genres",
        "exclude_genres",
        "tags",
        "exclude_tags",
        "min",
        "max",
        "types",
        "status",
        "manga_status",
    ] {
        let terms = filter_text(filters, key);
        if terms.is_empty() {
            continue;
        }
        if matches!(key, "min" | "max") {
            url.push_str(&format!("&year%5B{key}%5D={}", decimal(terms)?));
            continue;
        }
        if data.is_none() {
            data = Some(script_data(
                &document(&format!("{SITE}/manga-list"))?,
                "window.__DATA__ = ",
            )?);
        }
        taxonomy(&data.as_ref().ok_or(BAD)?["filters"], key, terms, &mut url)?;
    }
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q.trim())));
    }
    let doc = document(&format!("{url}&page={n}"))?;
    let mut books = vec![];
    for a in doc.select("a.media-card[href]")? {
        let path = href(&a)?;
        validate(&path)?;
        let src = a.attr("data-src").filter(|s| !s.is_empty()).or_else(|| {
            let style = a.attr("style")?;
            Some(
                style
                    .split_once("url(")?
                    .1
                    .split_once(')')?
                    .0
                    .trim_matches(['\'', '"'])
                    .to_string(),
            )
        });
        books.push(book(
            &path,
            &field(&a, ".media-card__title")?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    Ok(BookPage {
        has_next_page: books.len() >= 30,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    let mut people = vec![];
    let mut genres = vec![];
    for row in doc.select(".info-list__row")? {
        let Some(value) = field(&row, "span")? else {
            continue;
        };
        match field(&row, "strong")?.as_deref() {
            Some("Автор" | "Художник") if !people.contains(&value) => {
                people.push(value)
            }
            Some("Статус тайтла") => status = Some(value),
            Some("Тип") => genres.push(value),
            _ => {}
        }
    }
    for tag in doc.select("a[href*='genres[include]'], a[href*='tags[include]']")? {
        if !genres.contains(&tag.text()) {
            genres.push(tag.text());
        }
    }
    let poster = attr(&doc, ".manga__image img", "data-src")?
        .or(attr(&doc, ".manga__image img", "src")?)
        .filter(|s| !s.ends_with("/preroll.svg"))
        .or(attr(&doc, "meta[property='og:image']", "content")?);
    Ok(BookDetails {
        key,
        title: field(&doc, "h1[itemprop=name]")?
            .or(field(&doc, "h1")?)
            .ok_or(BAD)?,
        status,
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        cover_url: cover(poster.as_deref()),
        description: field(&doc, ".info-desc__content")?,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for row in doc.select(".chapter-item")? {
        let Some(a) = row.select_first(".chapter-item__name a[href]")? else {
            continue;
        };
        let volume = row
            .attr("data-volume")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "1".into());
        let number = row.attr("data-number").unwrap_or_default();
        let mut name = a.text();
        if name.is_empty() {
            name = format!("Том {volume}. Глава {number}");
        }
        let item = chapter(path, &href(&a)?, &name, number.parse().ok())?;
        publication.credit(&item, field(&row, ".chapter-item__added span")?.as_deref());
        chapters.push(item);
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let data = script_data(&doc, "window.__pg = ")?;
    let mut pages = vec![];
    for row in array(&data)? {
        pages.push((
            row["p"].as_u64().ok_or(BAD)?,
            image(SITE, required(&row["u"])?)?,
        ));
    }
    pages.sort_by_key(|page| page.0);
    Ok(Images::Direct(
        pages.into_iter().map(|pair| pair.1).collect(),
    ))
}
