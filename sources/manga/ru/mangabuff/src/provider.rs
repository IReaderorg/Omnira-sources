use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировать по",
    options: &[
        ("Популярные", "real_views"),
        ("Обновленные", "updated_at"),
        ("По рейтингу", "rating"),
        ("По новинкам", "created_at"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанр +".into(),
        },
        FilterDef::Text {
            id: "without_genres".into(),
            label: "Жанр −".into(),
        },
        FilterDef::Text {
            id: "type_id".into(),
            label: "Тип +".into(),
        },
        FilterDef::Text {
            id: "without_type_id".into(),
            label: "Тип −".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги +".into(),
        },
        FilterDef::Text {
            id: "without_tags".into(),
            label: "Теги −".into(),
        },
        FilterDef::Text {
            id: "status_id".into(),
            label: "Статус".into(),
        },
        FilterDef::Text {
            id: "age_rating".into(),
            label: "Возрастной рейтинг".into(),
        },
        FilterDef::Text {
            id: "rating".into(),
            label: "Рейтинг".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Год выпуска".into(),
        },
        FilterDef::Text {
            id: "chapters".into(),
            label: "Количество глав".into(),
        },
    ]
}

const TYPE: &[(&str, &str)] = &[
    ("Манга", "1"),
    ("OEL-манга", "2"),
    ("Манхва", "3"),
    ("Маньхуа", "4"),
    ("Сингл", "5"),
    ("Руманга", "6"),
    ("Комикс западный", "7"),
];
const STATUS: &[(&str, &str)] = &[
    ("Завершен", "1"),
    ("Продолжается", "2"),
    ("Заморожен", "3"),
    ("Заброшен", "4"),
];
const AGE: &[(&str, &str)] = &[("18+", "18+"), ("16+", "16+")];
const RATING: &[(&str, &str)] = &[
    ("Рейтинг 50%+", "5"),
    ("Рейтинг 60%+", "6"),
    ("Рейтинг 70%+", "7"),
    ("Рейтинг 80%+", "8"),
    ("Рейтинг 90%+", "9"),
];
const CHAPTERCOUNT: &[(&str, &str)] = &[
    ("<50", "0"),
    ("50-100", "50"),
    ("100-200", "100"),
    (">200", "200"),
];

fn codes(terms: &str, options: &[(&str, &str)]) -> ResultOf<Vec<String>> {
    terms
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|term| {
            options
                .iter()
                .find(|(label, value)| *label == term || *value == term)
                .map(|(_, value)| value.to_string())
                .ok_or_else(|| UNSUPPORTED.into())
        })
        .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(result) = crate::links::linked(q, n, "manga/", false)? {
        return Ok(result);
    }
    let url = if !q.is_empty() {
        format!("{SITE}/search?type=manga&q={}&page={n}", encode(q))
    } else {
        let mut params = vec![];
        let mut taxonomy = None;
        for key in [
            "genres",
            "without_genres",
            "type_id",
            "without_type_id",
            "tags",
            "without_tags",
            "status_id",
            "age_rating",
            "rating",
            "year",
            "chapters",
        ] {
            let terms = filter_text(filters, key);
            if terms.is_empty() {
                continue;
            }
            let values = match key {
                "type_id" | "without_type_id" => codes(terms, TYPE)?,
                "status_id" => codes(terms, STATUS)?,
                "age_rating" => codes(terms, AGE)?,
                "rating" => codes(terms, RATING)?,
                "chapters" => codes(terms, CHAPTERCOUNT)?,
                "year" => terms
                    .split(',')
                    .map(|s| decimal(s.trim()).map(str::to_owned))
                    .collect::<ResultOf<Vec<_>>>()?,
                _ => {
                    if taxonomy.is_none() {
                        taxonomy = Some(document(&format!("{SITE}/manga/"))?);
                    }
                    let name = key.trim_start_matches("without_");
                    let elements = taxonomy
                        .as_ref()
                        .ok_or(BAD)?
                        .select(&format!(".sl-select[name='{name}[]'] option"))?;
                    let mut values = vec![];
                    for term in terms.split(',').map(str::trim) {
                        let option = elements
                            .iter()
                            .find(|el| {
                                el.text() == term || el.attr("value").as_deref() == Some(term)
                            })
                            .ok_or(UNSUPPORTED)?;
                        values.push(option.attr("value").filter(|s| !s.is_empty()).ok_or(BAD)?);
                    }
                    values
                }
            };
            for value in values {
                params.push(format!("{key}%5B%5D={}", encode(&value)));
            }
        }
        let sort = if mode == "latest" {
            "updated_at"
        } else {
            SORT.selected(filters)?.unwrap_or("real_views")
        };
        params.push(format!("sort={sort}&page={n}"));
        format!("{SITE}/manga?{}", params.join("&"))
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".cards .cards__item")? {
        let Some(link) = card.select_first("a")? else {
            continue;
        };
        let Some(path) = href(&link).ok().filter(|p| validate(p).is_ok()) else {
            continue;
        };
        let Some(title) = field(&card, ".cards__name")? else {
            continue;
        };
        let slug = path
            .trim_end_matches('/')
            .strip_prefix("manga/")
            .ok_or(BAD)?;
        books.push(book(
            &path,
            &title,
            Some(&format!("{SITE}/img/manga/posters/{slug}.jpg")),
        )?);
    }
    let has_next_page = doc
        .select(".pagination .pagination__button a")?
        .iter()
        .any(|a| a.text().contains("Вперёд"));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let genres = doc.select(".manga__middle-links > a:not(:last-child), .manga-mobile__info > a:not(:last-child), .tags > .tags__item")?
        .iter().map(|a| a.text()).collect();
    Ok(BookDetails {
        key,
        title: field(&doc, "h1, .manga__name, .manga-mobile__name")?.ok_or(BAD)?,
        author: None,
        genres,
        status: field(
            &doc,
            ".manga__middle-links > a:last-child, .manga-mobile__info > a:last-child",
        )?,
        cover_url: cover(attr(&doc, ".manga__img img, img.manga-mobile__image", "src")?.as_deref()),
        description: field(&doc, ".manga__description")?,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut links = doc.select("a.chapters__item")?;
    if doc.select_first(".load-chapters-trigger")?.is_some() {
        let id = attr(&doc, ".manga", "data-id")?.ok_or(BAD)?;
        let v = form_query(
            &format!("{SITE}/chapters/load"),
            &format!("manga_id={}", decimal(&id)?),
        )?;
        let fragment = Node::parse(required(&v["content"])?)?;
        links.extend(fragment.select("a.chapters__item")?);
    }
    let mut chapters = vec![];
    for a in links {
        let title = a
            .select(".chapters__volume, .chapters__value, .chapters__name")?
            .iter()
            .map(|e| e.text())
            .collect::<Vec<_>>()
            .join(" ");
        let number =
            field(&a, ".chapters__value")?.and_then(|s| s.split_whitespace().last()?.parse().ok());
        chapters.push(chapter(path, &href(&a)?, &title, number)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".reader__pages img", &["data-src", "src"], false)
}
