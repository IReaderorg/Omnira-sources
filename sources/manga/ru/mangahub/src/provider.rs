use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "sort".into(),
            label: "Сортировка".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Тип (+/−)".into(),
        },
        FilterDef::Text {
            id: "formats".into(),
            label: "Формат (+/−)".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры (+/−)".into(),
        },
        FilterDef::Text {
            id: "status".into(),
            label: "Статус (+/−)".into(),
        },
        FilterDef::Text {
            id: "translation".into(),
            label: "Перевод (+/−)".into(),
        },
        FilterDef::Text {
            id: "age".into(),
            label: "Возраст (+/−)".into(),
        },
        FilterDef::Text {
            id: "country".into(),
            label: "Страна (+/−)".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги (+/−)".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Год (от:до)".into(),
        },
        FilterDef::Text {
            id: "items".into(),
            label: "Главы (от:до)".into(),
        },
        FilterDef::Text {
            id: "rating".into(),
            label: "Рейтинг (от:до)".into(),
        },
    ]
}

fn range(key: &str, text: &str) -> ResultOf<String> {
    let (min, max) = text.split_once(':').unwrap_or((text, ""));
    let mut path = key.to_owned();
    for (label, raw) in [("from", min.trim()), ("to", max.trim())] {
        if raw.is_empty() {
            continue;
        }
        let value = if key == "rating" {
            let rating = raw.parse::<f32>().map_err(|_| UNSUPPORTED)?;
            if !rating.is_finite() {
                return Err(UNSUPPORTED.into());
            }
            format!("{:.1}", rating.clamp(0., 10.))
        } else {
            let v = raw.parse::<u32>().map_err(|_| UNSUPPORTED)?;
            if v == 0 {
                return Err(UNSUPPORTED.into());
            }
            v.to_string()
        };
        path.push_str(&format!("-{label}-{value}"));
    }
    if path == key {
        return Err(UNSUPPORTED.into());
    }
    Ok(path)
}

fn options(doc: &Node, id: &str, text: &str) -> ResultOf<String> {
    let form_id = match id {
        "translation" => "statusTranslation",
        "age" => "ageRating",
        _ => id,
    };
    let selector = if id == "sort" {
        ".select-menu-list .select-menu-item".into()
    } else {
        format!("#filter_{form_id} .filter-item")
    };
    let choices = doc.select(&selector)?;
    let mut yes = vec![];
    let mut no = vec![];
    for raw in text.split(',').map(str::trim) {
        let term = raw.trim_start_matches(['-', '+']).trim();
        let mut value = None;
        for row in &choices {
            let Some(v) = attr(row, "input", "value")? else {
                continue;
            };
            let label = field(row, "label")?.unwrap_or_else(|| row.text());
            if label.trim() == term || v == term {
                value = Some(v);
                break;
            }
        }
        let code = encode(&value.ok_or(UNSUPPORTED)?);
        if id == "sort" {
            return Ok(code);
        }
        if raw.starts_with('-') {
            no.push(code);
        } else {
            yes.push(code);
        }
    }
    yes.sort();
    no.sort();
    let mut path = yes.join("-or-");
    if !no.is_empty() {
        if !path.is_empty() {
            path.push('-');
        }
        path.push_str(&format!("nor-{}", no.join("-nor-")));
    }
    Ok(format!("{id}-is-{path}"))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "title/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(result) = crate::links::linked(q, n, "title/", false)? {
        return Ok(result);
    }
    let mut url = if !q.is_empty() {
        format!("{SITE}/search/title?query={}", encode(q))
    } else {
        let mut url = format!("{SITE}/explore");
        let mut sort = if mode == "latest" {
            "update".to_string()
        } else {
            "rating".to_string()
        };
        if filters.iter().any(|v| !v.value.trim().is_empty()) {
            let form = document(&url)?;
            // Explore routes are positional. Sorted values and segment order both matter.
            for key in [
                "type",
                "formats",
                "genres",
                "status",
                "translation",
                "age",
                "country",
                "tags",
                "year",
                "items",
                "rating",
                "sort",
            ] {
                let value = filter_text(filters, key);
                if value.is_empty() {
                    continue;
                }
                let suffix = match key {
                    "year" | "items" | "rating" => range(key, value)?,
                    "sort" => {
                        sort = options(&form, key, value)?;
                        continue;
                    }
                    _ => options(&form, key, value)?,
                };
                url.push_str(&format!("/{suffix}"));
            }
        }
        format!("{url}/sort-is-{sort}")
    };
    if n > 1 {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&format!("page={n}"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div.item-grid")? {
        let Some(a) = card.select_first("a.fw-medium")? else {
            continue;
        };
        let Some(path) = href(&a).ok().filter(|p| validate(p).is_ok()) else {
            continue;
        };
        let title = a.text();
        if title.trim().is_empty() {
            continue;
        }
        books.push(book(
            &path,
            &title,
            attr(&card, "img.item-grid-image", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".pagination .page-item:last-child a")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    let mut status = vec![];
    for row in doc.select("*:has(> .attr-name + .attr-value)")? {
        let children = row.select(":scope > .attr-name, :scope > .attr-value")?;
        for pair in children.as_chunks::<2>().0 {
            let label = pair[0].text();
            if ["Автор", "Сценарист", "Художник"]
                .iter()
                .any(|s| label.contains(s))
            {
                people.extend(pair[1].select("a")?.iter().map(|el| el.text()));
            } else if label.contains("Томов") || label.contains("Перевод") {
                status.push(pair[1].text());
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".detail-panel h1")?.ok_or(BAD)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: (!status.is_empty()).then(|| status.join(", ")),
        genres: doc
            .select(".tags a")?
            .iter()
            .map(|a| a.text().trim_start_matches('#').to_owned())
            .collect(),
        description: field(&doc, ".markdown-style.text-expandable-content")?,
        cover_url: cover(attr(&doc, "img.cover-detail", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let doc = document(&format!("{SITE}/{}/chapters", path.trim_end_matches('/')))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut publication = Publication {
        title: field(&doc, ".detail-panel h1")?,
        ..Publication::default()
    };
    let mut translators = vec![];
    for row in doc.select("*:has(> .attr-name + .attr-value)")? {
        let children = row.select(":scope > .attr-name, :scope > .attr-value")?;
        for pair in children.as_chunks::<2>().0 {
            if !pair[0].text().contains("Переводчик") {
                continue;
            }
            for link in pair[1].select("a")? {
                let name = link.text().trim_end_matches(',').trim().to_owned();
                if !name.is_empty() && !translators.contains(&name) {
                    translators.push(name);
                }
            }
        }
    }
    let credit = translators.join(", ");
    for row in doc.select(".detail-items .detail-item")? {
        let a = row.select_first("div.align-items-center > a")?.ok_or(BAD)?;
        dates.push(
            field(&row, "div.text-muted")?
                .as_deref()
                .and_then(day_first)
                .unwrap_or_default(),
        );
        let title = a.text();
        let number = title
            .split_once("Глава")
            .and_then(|(_, s)| s.split_whitespace().next()?.parse().ok());
        let item = chapter(path, &href(&a)?, &title, number)?;
        publication.credit(&item, Some(&credit));
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.reader-viewer-img", &["data-src"], false)
}
