use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортувати",
    options: &[
        ("За переглядами", "popular"),
        ("За назвою", "title"),
        ("Популярне зараз", "trending"),
        ("Нещодавно додані", "newest"),
        ("За рейтингом", "rating"),
        ("Нещодавно оновлені", "updated"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Жанри".into(),
        },
        FilterDef::Text {
            id: "exclude_genre".into(),
            label: "Без жанрів".into(),
        },
        FilterDef::Text {
            id: "tag".into(),
            label: "Теги".into(),
        },
        FilterDef::Text {
            id: "exclude_tag".into(),
            label: "Без тегів".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Тип".into(),
        },
        FilterDef::Text {
            id: "exclude_type".into(),
            label: "Без типів".into(),
        },
        FilterDef::Text {
            id: "status".into(),
            label: "Статус".into(),
        },
        FilterDef::Text {
            id: "exclude_status".into(),
            label: "Без статусів".into(),
        },
        FilterDef::Text {
            id: "content_rating".into(),
            label: "Рейтинг вмісту".into(),
        },
    ]
}

const TYPES: &[(&str, &str)] = &[
    ("Манґа", "manga"),
    ("Манхва", "manhwa"),
    ("Маньхва", "manhua"),
    ("OEL", "oel"),
];

const STATES: &[(&str, &str)] = &[
    ("Онґоїнґ", "ongoing"),
    ("Завершено", "completed"),
    ("Перерва", "hiatus"),
    ("Скасовано", "cancelled"),
];

const RATINGS: &[(&str, &str)] = &[
    ("Загальне", "safe"),
    ("Спокусливе", "suggestive"),
    ("Еротичне", "erotica"),
    ("Доросле", "pornographic"),
];

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "title/")
}

fn taxonomy() -> ResultOf<Value> {
    let doc = document(&format!("{SITE}/catalog"))?;
    let script = doc
        .select_first("script#catalog-data")?
        .ok_or(BAD)?
        .outer_html();
    let (_, rest) = script.split_once('>').ok_or(BAD)?;
    let (body, _) = rest.rsplit_once("</script>").ok_or(BAD)?;
    serde_json::from_str(body).map_err(|_| BAD.into())
}

fn select<'a>(name: &str, group: &str, options: &'a Value) -> ResultOf<&'a str> {
    let values = match group {
        "type" => TYPES,
        "status" => STATES,
        "content_rating" => RATINGS,
        _ => {
            let key = if group == "genre" { "genres" } else { "tags" };
            for row in array(&options[key])? {
                if row["name_uk"] == name || row["slug"] == name {
                    return required(&row["slug"]);
                }
            }
            return Err(UNSUPPORTED.into());
        }
    };
    values
        .iter()
        .find(|(label, slug)| name == *label || name == *slug)
        .map(|(_, slug)| *slug)
        .ok_or_else(|| UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/title/")) {
        let path = format!("title/{}", raw.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = match mode {
        "latest" => "updated",
        "popular" => "popular",
        _ => SORT.selected(filters)?.unwrap_or("popular"),
    };
    let mut url = format!("{SITE}/api/catalog?");
    let mut options = Value::Null;
    for param in [
        "genre",
        "exclude_genre",
        "tag",
        "exclude_tag",
        "type",
        "exclude_type",
        "status",
        "exclude_status",
        "content_rating",
    ] {
        let group = param.trim_start_matches("exclude_");
        for label in filter_text(filters, param)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if options.is_null() && matches!(group, "tag" | "genre") {
                options = taxonomy()?;
            }
            let value = select(label, group, &options)?;
            url.push_str(&format!("{param}={}&", encode(value)));
        }
    }
    if !q.is_empty() {
        url.push_str(&format!("q={}&", encode(q)));
    }
    url.push_str(&format!("sort={sort}&page={n}&limit=24"));
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for item in array(&data["items"])? {
        let path = format!("title/{}", required(&item["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&item["name"])?,
            item["cover"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * 24 < data["total"].as_u64().ok_or(BAD)?,
    })
}

fn endpoint(path: &str) -> ResultOf<String> {
    Ok(format!(
        "{SITE}/api/titles/{}",
        path.strip_prefix("title/").ok_or(DENIED)?
    ))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = xhr_json(&endpoint(path)?)?;
    if data["slug"] != path.strip_prefix("title/").ok_or(BAD)? {
        return Err(DENIED.into());
    }
    let mut lines = vec![];
    let mut genres = vec![];
    for key in ["description", "name_en"] {
        lines.extend(data[key].as_str().map(str::to_owned));
    }
    if let Some(year) = data["year"].as_u64() {
        lines.push(format!("Рік випуску {year}"));
    }
    if let Some(aliases) = data["aliases"].as_array() {
        lines.extend(aliases.iter().filter_map(Value::as_str).map(str::to_owned));
    }
    for key in ["type", "content_rating"] {
        genres.extend(data[key].as_str().map(str::to_owned));
    }
    for key in ["genres", "tags"] {
        for item in array(&data[key])? {
            genres.push(required(&item["name_uk"])?.to_owned());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&data["name"])?.into(),
        author: None,
        genres,
        status: data["status"].as_str().map(str::to_owned),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(data["cover"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let data = xhr_json(&format!(
        "{}/chapters?page={n}&sort=desc&perpage=100",
        endpoint(path)?
    ))?;
    let mut chapters = vec![];
    for row in array(&data["items"])? {
        let number = row["number"].as_f64().ok_or(BAD)?;
        let title = format!("{} · Перекладено ШІ", required(&row["name"])?);
        chapters.push(chapter(
            path,
            &number.to_string(),
            &title,
            Some(number as f32),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: u64::from(n) < data["pages"].as_u64().ok_or(BAD)?,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{}/chapters/{id}", endpoint(path)?))?;
    let urls = array(&data["pages"])?
        .iter()
        .map(|row| image(SITE, required(&row["url"])?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
