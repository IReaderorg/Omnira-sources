use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортувати за",
    options: &[
        ("За кількістю вподобайок", "likes"),
        ("За оновленнями", "lastUpdated"),
        ("За кількістю переглядів", "views"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Тип",
    options: &[
        ("Всі типи", ""),
        ("Артбук", "Артбук"),
        ("Вебкомікс", "Вебкомікс"),
        ("Графічний роман", "Графічний роман"),
        ("Мальопис", "Мальопис"),
        ("Манхва", "Манхва"),
        ("Маньхва", "Маньхва"),
        ("Манґа", "Манґа"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус",
    options: &[
        ("Будь-який статус", ""),
        ("Анонс", "Анонс"),
        ("Завершено", "Завершено"),
        ("Онґоїнґ", "Онґоїнґ"),
        ("Покинуто", "Покинуто"),
        ("Призупинено", "Призупинено"),
    ],
};
const TRANSLATION: Select<'static> = Select {
    id: "translation",
    label: "Переклад",
    options: &[
        ("Будь-який статус", ""),
        ("Анонс", "Анонс"),
        ("Завершено", "Завершено"),
        ("Перекладається", "Перекладається"),
        ("Покинуто", "Покинуто"),
        ("Призупинено", "Призупинено"),
    ],
};
const CONTENT: Select<'static> = Select {
    id: "content",
    label: "Тип контенту",
    options: &[
        ("Весь контент, без обмежень", "all"),
        ("Без контенту 18+", "NOT_IN"),
        ("Лише 18+", "IN"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Напрям",
    options: &[("За спаданням", "DESC"), ("За зростанням", "ASC")],
};

const TYPES: &[(&str, &str)] = &[
    ("artbook", "Артбук"),
    ("webcomic", "Вебкомікс"),
    ("graphic", "Графічний роман"),
    ("comic", "Мальопис"),
    ("manhwa", "Манхва"),
    ("manhua", "Маньхва"),
    ("manga", "Манґа"),
];
const GENRES: &[(&str, &str)] = &[
    ("apocalypse", "Апокаліпсис"),
    ("oneshot", "Ваншот"),
    ("western", "Вестерн"),
    ("heroic", "Героїчне фентезі"),
    ("gothic", "Готика"),
    ("dementia", "Деменція"),
    ("detective", "Детектив"),
    ("josei", "Джьосей"),
    ("doujinshi", "Доджінші"),
    ("drama", "Драма"),
    ("action", "Екшн"),
    ("erotica", "Еротика"),
    ("ecchi", "Еччі"),
    ("horror", "Жахи"),
    ("isekai", "Ісекай"),
    ("history", "Історія"),
    ("yonkoma", "Йонкома"),
    ("comedy", "Комедія"),
    ("magic", "Магія"),
    ("mahou_shoujo", "Махо-шьоджьо"),
    ("mahou_shounen", "Махо-шьонен"),
    ("mecha", "Меха"),
    ("mystery", "Містика"),
    ("scifi", "Наукова фантастика"),
    ("omegaverse", "Омегаверс"),
    ("parody", "Пародія"),
    ("slice", "Повсякденність"),
    ("post_apocalypse", "Постапокаліпсис"),
    ("adventure", "Пригоди"),
    ("psychology", "Психологія"),
    ("romance", "Романтика"),
    ("seinen", "Сейнен"),
    ("sports", "Спокон"),
    ("tragedy", "Трагедія"),
    ("thriller", "Триллер"),
    ("fiction", "Фантастика"),
    ("fantasy", "Фентезі"),
    ("philosophy", "Філософія"),
    ("shoujo", "Шьоджьо"),
    ("shoujo_ai", "Шьоджьо-ай"),
    ("shounen", "Шьонен"),
    ("shounen_ai", "Шьонен-ай"),
    ("yuri", "Юрі"),
    ("yaoi", "Яой"),
];

#[derive(Default)]
pub struct Preferences;

impl Profile for Preferences {
    fn index_title(path: &str) -> ResultOf<Option<String>> {
        Ok(Some(details(path)?.title))
    }

    fn fields() -> Vec<Field> {
        vec![
            choices(
                "pref_types_exclude",
                "multi",
                "Приховані категорії",
                None,
                TYPES,
            ),
            choices(
                "pref_genres_exclude",
                "multi",
                "Приховані жанри",
                None,
                GENRES,
            ),
            choices(
                "pref_content_type",
                "choice",
                "Виберіть тип контенту для відображення",
                Some("all"),
                &[
                    ("all", "Весь контент, без обмежень"),
                    ("NOT_IN", "Без контенту 18+"),
                    ("IN", "Лише 18+"),
                ],
            ),
        ]
    }
}

fn excluded(key: &str, options: &'static [(&str, &str)]) -> ResultOf<Vec<&'static str>> {
    let Some(raw) = settings::get(key) else {
        return Ok(vec![]);
    };
    let keys: Vec<String> = serde_json::from_str(&raw).map_err(|_| DENIED)?;
    let mut values = vec![];
    for saved in keys {
        if key == "pref_types_exclude" && saved == "Новела" {
            continue;
        }
        let (_, label) = options
            .iter()
            .find(|&&(id, label)| saved == id || saved == label)
            .ok_or(DENIED)?;
        if !values.contains(label) {
            values.push(*label);
        }
    }
    Ok(values)
}

fn content_type() -> ResultOf<&'static str> {
    match settings::get("pref_content_type").as_deref() {
        None | Some("all") => Ok("all"),
        Some("IN") => Ok("IN"),
        Some("NOT_IN") => Ok("NOT_IN"),
        _ => Err(DENIED.into()),
    }
}

fn visible(
    row: &Value,
    hidden: &[&str],
    genres: &[&str],
    adult: &str,
    tags: &str,
) -> ResultOf<bool> {
    let kind = required(&row["type"])?;
    if kind == "Новела"
        || hidden.contains(&kind)
        || required(&row["title"])?.contains("Наша команда покидає Honey Manga")
        || (adult != "all" && (required(&row["adult"])? == "18+") != (adult == "IN"))
    {
        return Ok(false);
    }
    Ok(!row[tags].as_array().is_some_and(|values| {
        values
            .iter()
            .filter_map(Value::as_str)
            .any(|tag| genres.contains(&tag))
    }))
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        TRANSLATION.definition(),
        CONTENT.definition(),
        ORDER.definition(),
        FilterDef::Text {
            id: "hidden".into(),
            label: "Типи (приховати)".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанри".into(),
        },
        FilterDef::Text {
            id: "excludeGenres".into(),
            label: "Виключити жанри".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги".into(),
        },
        FilterDef::Text {
            id: "excludeTags".into(),
            label: "Виключити теги".into(),
        },
    ]
}

const API: &str = "https://data.api.honey-manga.com.ua";
const SEARCH: &str = "https://search.api.honey-manga.com.ua/v2/manga/pattern";
const STORAGE: &str = "https://hmvolumestorage.b-cdn.net/public-resources";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "book/")
}

fn terms<'a>(filters: &'a [FilterValue], key: &str) -> Vec<&'a str> {
    filter_text(filters, key)
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

fn filter(field: &str, operator: &str, values: &[&str]) -> Value {
    serde_json::json!({"filterBy":field, "filterOperator":operator, "filterValue":values})
}

fn catalog_body(
    mode: &str,
    n: u32,
    filters: &[FilterValue],
    hidden: &[&str],
    excluded_genres: &[&str],
    adult: &str,
) -> ResultOf<Value> {
    let order = ORDER.selected(filters)?.unwrap_or("DESC");
    let sort = if mode == "latest" {
        "lastUpdated"
    } else {
        SORT.selected(filters)?.unwrap_or("likes")
    };
    let mut conditions = vec![];
    if let Some(value) = TYPE.selected(filters)?.filter(|s| !s.is_empty()) {
        conditions.push(filter("type", "EQUAL", &[value]));
    }
    conditions.push(filter("type", "NOT_IN", hidden));
    if !excluded_genres.is_empty() {
        conditions.push(filter("genres", "NOT_IN", excluded_genres));
    }
    for (name, key, op) in [
        ("genres", "genres", "ALL"),
        ("tags", "tags", "ALL"),
        ("tags", "excludeTags", "NOT_IN"),
    ] {
        let values = terms(filters, key);
        if !values.is_empty() {
            conditions.push(filter(name, op, &values));
        }
    }
    for (name, def) in [("titleStatus", STATUS), ("translationStatus", TRANSLATION)] {
        if let Some(value) = def.selected(filters)?.filter(|s| !s.is_empty()) {
            conditions.push(filter(name, "EQUAL", &[value]));
        }
    }
    if adult != "all" {
        conditions.push(filter("adult", adult, &["18+"]));
    }
    Ok(
        serde_json::json!({"page":n, "pageSize":30, "sort":{"sortBy":sort,"sortOrder":order}, "filters":conditions}),
    )
}

// Frames are returned as /file or public-resources/file. Posters may be
// bare IDs. Keep every component inside the existing public storage folder.
fn resource(raw: &str, poster: bool) -> ResultOf<String> {
    let tail = raw
        .strip_prefix("/public-resources/")
        .or_else(|| raw.strip_prefix("public-resources/"))
        .or_else(|| raw.strip_prefix('/'))
        .or_else(|| poster.then_some(raw))
        .ok_or(DENIED)?;
    if tail.is_empty()
        || tail.contains([':', '?', '#'])
        || ["%2e", "%2f", "%5c", "%25"]
            .iter()
            .any(|s| tail.to_ascii_lowercase().contains(s))
        || tail
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err(DENIED.into());
    }
    let url = format!("{STORAGE}/{tail}");
    origin(&url)?;
    Ok(url)
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("book/{}", required(&row["id"])?);
    validate(&path)?;
    let title = required(&row["title"])?;
    if title.contains("Наша команда покидає Honey Manga") {
        return Err("source.removed".into());
    }
    if row["type"] == "Новела" {
        return Err(UNSUPPORTED.into());
    }
    let src = row["posterId"]
        .as_str()
        .and_then(|s| resource(s, true).ok());
    book(&path, title, src.as_deref())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if n > 1 && !q.is_empty() {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if q.starts_with(&format!("{SITE}/")) {
        let raw = local_path(q)?;
        let parts = raw.trim_end_matches('/').split('/').collect::<Vec<_>>();
        let id = match parts.as_slice() {
            ["book", id] | ["read", _, id] => id,
            _ => return Err(DENIED.into()),
        };
        let path = format!("book/{id}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut hidden = terms(filters, "hidden");
    hidden.extend(excluded("pref_types_exclude", TYPES)?);
    hidden.sort_unstable();
    hidden.dedup();
    if !hidden.contains(&"Новела") {
        hidden.push("Новела");
    }
    let mut genres = terms(filters, "excludeGenres");
    genres.extend(excluded("pref_genres_exclude", GENRES)?);
    genres.sort_unstable();
    genres.dedup();
    let saved = content_type()?;
    let requested = CONTENT.selected(filters)?.unwrap_or("all");
    let adult = match (saved, requested) {
        ("all", value) | (value, "all") => value,
        (a, b) if a == b => a,
        _ => return Err(DENIED.into()),
    };
    let (rows, more) = if q.is_empty() {
        let body = catalog_body(mode, n, filters, &hidden, &genres, adult)?;
        let mut result = api_query(&format!("{API}/v2/manga/cursor-list"), body, None)?;
        let more = result["cursorNext"]
            .as_object()
            .is_some_and(|v| !v.is_empty());
        (result["data"].take(), more)
    } else {
        if q.chars().count() < 3 {
            return Err(UNSUPPORTED.into());
        }
        let clean: String = q
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect();
        if clean.trim().is_empty() {
            return Err(UNSUPPORTED.into());
        }
        (
            xhr_json(&format!("{SEARCH}?query={}", encode(&clean)))?,
            false,
        )
    };
    let mut books = vec![];
    for row in array(&rows)? {
        if !visible(row, &hidden, &genres, adult, "genres")? {
            continue;
        }
        books.push(card(row)?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let id = path.strip_prefix("book/").ok_or(DENIED)?;
    let row = xhr_json(&format!("{API}/manga/{id}"))?;
    if row["id"] != id
        || !visible(
            &row,
            &excluded("pref_types_exclude", TYPES)?,
            &excluded("pref_genres_exclude", GENRES)?,
            content_type()?,
            "genresAndTags",
        )?
    {
        return Err(DENIED.into());
    }
    let item = card(&row)?;
    let mut genres = vec![];
    if row["adult"] == "18+" {
        genres.push("18+".to_owned());
    }
    genres.push(required(&row["type"])?.into());
    genres.extend(
        row["genresAndTags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    );
    let names: Vec<_> = row["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        genres,
        author: (!names.is_empty()).then(|| names.join(", ")),
        description: row["description"].as_str().map(str::to_owned),
        status: row["titleStatus"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let id = path.strip_prefix("book/").ok_or(DENIED)?;
    let url = format!("{API}/v3/comics/{id}/chapters?sortOrder=DESC&page={n}&pageSize=1000");
    let result = xhr_json(&url)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&result["data"])? {
        if row["mangaId"] != id {
            return Err(DENIED.into());
        }
        if row["isMonetized"].as_bool().ok_or(DENIED)? {
            continue;
        }
        let slug = required(&row["id"])?;
        work_path(slug, "")?;
        let volume = row["volume"].as_i64().ok_or(BAD)?;
        let major = row["chapterNum"].as_u64().ok_or(BAD)?;
        let minor = row["subChapterNum"].as_u64().ok_or(BAD)?;
        let mut label = format!("Том {volume} - Розділ {major}");
        if minor != 0 {
            label.push_str(&format!(".{minor}"));
        }
        let name = row["title"].as_str().unwrap_or("");
        if !matches!(name, "" | "-" | "--" | "title" | "Title")
            && !name.to_lowercase().contains("розділ")
        {
            label.push(' ');
            label.push_str(name);
        }
        let number = format!("{major}.{minor}").parse::<f32>().map_err(|_| BAD)?;
        dates.push(row["lastUpdated"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(
            path,
            &format!("read/{slug}/{id}"),
            &label,
            Some(number),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: u64::from(n) * 1000 < result["total"].as_u64().ok_or(BAD)?,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (slug, parent) = id
        .strip_prefix("read/")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    if path.strip_prefix("book/") != Some(parent) {
        return Err(DENIED.into());
    }
    let data = xhr_json(&format!("{API}/v3/chapters/{slug}/frames"))?;
    let mut pages = std::collections::BTreeMap::new();
    for frame in array(&data)? {
        let order = frame["frameIndex"].as_u64().ok_or(BAD)?;
        let raw = required(&frame["dataUrl"])?;
        let url = resource(raw, false)?;
        if pages.insert(order, url).is_some() {
            return Err(BAD.into());
        }
    }
    Ok(Images::Direct(pages.into_values().collect()))
}
