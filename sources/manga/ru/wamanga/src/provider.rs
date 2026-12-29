use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировать по",
    options: &[
        ("Обновлениям", "updatedAt"),
        ("Лайкам", "likes"),
        ("Новизне", "createdAt"),
        ("Просмотрам", "views"),
        ("Алфавиту", "alphabetical"),
    ],
};
const DIR: Select<'static> = Select {
    id: "dir",
    label: "Порядок",
    options: &[("По убыванию", "true"), ("По возрастанию", "false")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIR.definition(),
        FilterDef::Text {
            id: "types".into(),
            label: "Тип тайтла".into(),
        },
        FilterDef::Text {
            id: "statuses".into(),
            label: "Статус тайтла".into(),
        },
        FilterDef::Text {
            id: "translations".into(),
            label: "Статус перевода".into(),
        },
        FilterDef::Text {
            id: "pegi".into(),
            label: "Возраст".into(),
        },
        FilterDef::Text {
            id: "from".into(),
            label: "Год от".into(),
        },
        FilterDef::Text {
            id: "to".into(),
            label: "Год до".into(),
        },
    ]
}

const TYPE: &[(&str, &str)] = &[
    ("Манга", "manga"),
    ("Манхва", "manhwa"),
    ("Манхуа", "manhua"),
    ("Комикс", "comic"),
    ("Рукопись", "manuscript"),
];
const STATUS: &[(&str, &str)] = &[
    ("Онгоинг", "ongoing"),
    ("Завершено", "completed"),
    ("Перерыв", "hiatus"),
    ("Отменено", "cancelled"),
    ("Неизвестно", "unknown"),
    ("Заброшено", "abandoned"),
    ("Анонсировано", "announced"),
];
const TRANSLATIONSTATUS: &[(&str, &str)] = &[
    ("Онгоинг", "ongoing"),
    ("Завершено", "completed"),
    ("Перерыв", "hiatus"),
    ("Отменено", "cancelled"),
    ("Неизвестно", "unknown"),
    ("Заброшено", "abandoned"),
    ("Анонсировано", "announced"),
];
const PEGI: &[(&str, &str)] = &[
    ("3+", "3+"),
    ("6+", "6+"),
    ("12+", "12+"),
    ("16+", "16+"),
    ("18+", "18+"),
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

use crate::svelte::Table;

const SUFFIX: &str = "__data.json?x-sveltekit-invalidated=001";

fn load(route: &str) -> ResultOf<Table> {
    let text = fetch(&format!("{SITE}/{route}"), true)?;
    let first = text.lines().find(|s| !s.trim().is_empty()).ok_or(BAD)?;
    let mut response: Value = serde_json::from_str(first).map_err(|_| BAD)?;
    let node = response["nodes"]
        .as_array_mut()
        .ok_or(BAD)?
        .iter_mut()
        .rev()
        .find(|v| v["type"] == "data")
        .ok_or(BAD)?;
    Table::from_node(node)
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (kind, _) = path.split_once('/').ok_or(DENIED)?;
    if !TYPE.iter().any(|(_, v)| *v == kind) {
        return Err(DENIED.into());
    }
    work_path(path, &format!("{kind}/"))
}

fn route(t: &Table, row: &Value) -> ResultOf<String> {
    let path = format!(
        "{}/{}",
        t.string(row, "type").ok_or(BAD)?,
        t.string(row, "slug").ok_or(BAD)?
    );
    validate(&path)?;
    Ok(path)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?
            .split('/')
            .take(2)
            .collect::<Vec<_>>()
            .join("/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!(
        "catalog/__data.json?offset={}&limit=24&x-sveltekit-invalidated=001",
        u64::from(n.saturating_sub(1)) * 24
    );
    if !q.is_empty() {
        url.push_str(&format!("&query={}", encode(q.trim())));
    }
    let sort = match mode {
        "popular" => "likes",
        "latest" => "updatedAt",
        _ => SORT.selected(filters)?.unwrap_or("updatedAt"),
    };
    let dir = DIR.selected(filters)?.unwrap_or("true");
    url.push_str(&format!("&sortKey={sort}&sortDescending={dir}"));
    for (key, param, options) in [
        ("types", "types", TYPE),
        ("statuses", "statuses", STATUS),
        ("translations", "translationStatuses", TRANSLATIONSTATUS),
        ("pegi", "pegiRatings", PEGI),
    ] {
        for value in codes(filter_text(filters, key), options)? {
            url.push_str(&format!("&{param}={}", encode(&value)));
        }
    }
    for (key, param) in [("from", "releaseYearFrom"), ("to", "releaseYearTo")] {
        let value = filter_text(filters, key);
        if !value.is_empty() {
            let year = value.parse::<u32>().map_err(|_| UNSUPPORTED)?;
            if !(1990..=2100).contains(&year) {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("&{param}={year}"));
        }
    }
    let table = load(&url)?;
    let mut books = vec![];
    for item in array(table.root("initialMangas")?)? {
        let row = table.at(item)?;
        books.push(book(
            &route(&table, row)?,
            table.string(row, "title").ok_or(BAD)?,
            table.string(row, "coverUrl"),
        )?);
    }
    Ok(BookPage {
        has_next_page: books.len() >= 24,
        books,
    })
}

fn detail(path: &str) -> ResultOf<Table> {
    let table = load(&format!("{path}/{SUFFIX}"))?;
    if route(&table, table.root("manga")?)? != path {
        return Err(DENIED.into());
    }
    Ok(table)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let table = detail(path)?;
    let row = table.root("manga")?;
    let strings = |key: &str| -> Vec<String> {
        table
            .at(&row[key])
            .ok()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| table.at(v).ok()?.as_str())
            .filter(|s| *s != "N/A")
            .map(str::to_owned)
            .collect()
    };
    let mut people = strings("authors");
    people.extend(strings("artists"));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: table.string(row, "title").ok_or(BAD)?.into(),
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: table.string(row, "statusTitle").map(str::to_owned),
        description: table.string(row, "description").map(str::to_owned),
        genres: strings("genres"),
        cover_url: cover(table.string(row, "coverUrl")),
    })
}

fn position(table: &Table, row: &Value) -> ResultOf<String> {
    let v = table.at(&row["position"])?;
    if v.is_number() {
        return Ok(v.to_string());
    }
    Ok(required(v)?.to_owned())
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let table = detail(path)?;
    let row = table.root("manga")?;
    let mut chapters = vec![];
    for value in array(table.at(&row["chapters"])?)? {
        let id = position(&table, table.at(value)?)?;
        work_path(&id, "")?;
        chapters.push(chapter(path, &id, &format!("Глава {id}"), id.parse().ok())?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let table = load(&format!("{path}/glava-{id}/{SUFFIX}"))?;
    let mut pages = vec![];
    for value in array(table.at(&table.root("chapter")?["files"])?)? {
        let row = table.at(value)?;
        let order = position(&table, row)?.parse::<f64>().unwrap_or_default();
        let url = image(SITE, table.string(row, "diskFile").ok_or(BAD)?)?;
        pages.push((order, url));
    }
    pages.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(Images::Direct(pages.into_iter().map(|p| p.1).collect()))
}
