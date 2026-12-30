use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортувати",
    options: &[
        ("Популярні за місяць", "pop"),
        ("Популярні за тиждень", "week"),
        ("Нові на сайті", "new"),
        ("За оцінкою", "rate"),
        ("Найбільше коментарів", "comm"),
        ("Найбільше переглядів", "views"),
        ("Найбільше розділів", "ch"),
        ("За назвою (А–Я)", "name"),
        ("Рік: новіші", "year"),
        ("Рік: старіші", "old"),
        ("Манґа", "manga"),
        ("Манхва", "manhwa"),
        ("Маньхва", "manhua"),
        ("Вебманхва", "web-manhwa"),
        ("Вебманьхва", "web-manhua"),
        ("Ваншот", "one-shot"),
        ("Доджінші", "dojinshi"),
        ("Мальопис", "malopys"),
        ("Будь-який вік", "0"),
        ("Від 12 років", "12"),
        ("Від 16 років", "16"),
        ("Від 18 років", "18"),
        ("Триває", "Триває"),
        ("Закінчено", "Закінчений"),
        ("Невідомо", "Невідомо"),
        ("Покинуто", "Покинуто"),
        ("Заморожено", "Заморожено"),
    ],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Тип",
    options: &[
        ("Усі", ""),
        ("Манґа", "manga"),
        ("Манхва", "manhwa"),
        ("Маньхва", "manhua"),
        ("Вебманхва", "web-manhwa"),
        ("Вебманьхва", "web-manhua"),
        ("Ваншот", "one-shot"),
        ("Доджінші", "dojinshi"),
        ("Мальопис", "malopys"),
        ("Будь-який вік", "0"),
        ("Від 12 років", "12"),
        ("Від 16 років", "16"),
        ("Від 18 років", "18"),
        ("Триває", "Триває"),
        ("Закінчено", "Закінчений"),
        ("Невідомо", "Невідомо"),
        ("Покинуто", "Покинуто"),
        ("Заморожено", "Заморожено"),
    ],
};
const AGE: Select<'static> = Select {
    id: "age",
    label: "Вік",
    options: &[
        ("Усі", ""),
        ("Будь-який вік", "0"),
        ("Від 12 років", "12"),
        ("Від 16 років", "16"),
        ("Від 18 років", "18"),
        ("Триває", "Триває"),
        ("Закінчено", "Закінчений"),
        ("Невідомо", "Невідомо"),
        ("Покинуто", "Покинуто"),
        ("Заморожено", "Заморожено"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус перекладу",
    options: &[
        ("Усі", ""),
        ("Триває", "Триває"),
        ("Закінчено", "Закінчений"),
        ("Невідомо", "Невідомо"),
        ("Покинуто", "Покинуто"),
        ("Заморожено", "Заморожено"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        CATEGORY.definition(),
        AGE.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "g".into(),
            label: "Жанри".into(),
        },
        FilterDef::Text {
            id: "xg".into(),
            label: "Виключити жанри".into(),
        },
        FilterDef::Text {
            id: "c1".into(),
            label: "Розділів від".into(),
        },
        FilterDef::Text {
            id: "c2".into(),
            label: "Розділів до".into(),
        },
        FilterDef::Text {
            id: "y1".into(),
            label: "Рік від".into(),
        },
        FilterDef::Text {
            id: "y2".into(),
            label: "Рік до".into(),
        },
    ]
}

fn manga_id(path: &str) -> ResultOf<&str> {
    if !path.starts_with("mangas/") || !path.ends_with(".html") || local_path(path)? != path {
        return Err(DENIED.into());
    }
    let slug = path.rsplit('/').next().ok_or(DENIED)?;
    let len = slug.bytes().take_while(u8::is_ascii_digit).count();
    decimal(&slug[..len])
}

pub fn validate(path: &str) -> ResultOf<()> {
    manga_id(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/mangas/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/engine/ajax/mgsearch.php?mode=catalog");
    if ["g", "xg"]
        .iter()
        .any(|key| !filter_text(filters, key).is_empty())
    {
        let data = xhr_json(&format!("{SITE}/engine/ajax/mgsearch.php?mode=meta"))?;
        let genres = array(&data["genres"])?;
        for key in ["g", "xg"] {
            let mut ids = vec![];
            for name in filter_text(filters, key)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let row = genres
                    .iter()
                    .find(|r| {
                        r["name"] == name || r["id"].as_u64().is_some_and(|v| v.to_string() == name)
                    })
                    .ok_or(UNSUPPORTED)?;
                ids.push(row["id"].as_u64().ok_or(BAD)?.to_string());
            }
            if !ids.is_empty() {
                url.push_str(&format!("&{key}={}", encode(&ids.join(","))));
            }
        }
    }
    for (key, def) in [("type", CATEGORY), ("st", STATUS), ("age", AGE)] {
        if let Some(value) = def.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&{key}={}", encode(value)));
        }
    }
    for key in ["c1", "c2", "y1", "y2"] {
        let raw = filter_text(filters, key);
        if raw.is_empty() {
            continue;
        }
        let mut value = raw.parse::<u32>().map_err(|_| UNSUPPORTED)?;
        if value == 0 {
            continue;
        }
        if key.starts_with('y') {
            value = value.max(1961);
        }
        url.push_str(&format!("&{key}={value}"));
        if key == "c1" {
            url.push_str(".1");
        }
    }
    let sort = if mode == "latest" {
        "new"
    } else {
        SORT.selected(filters)?.unwrap_or("pop")
    };
    url.push_str(&format!("&sort={sort}&page={n}&per=36"));
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q)));
    }
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["items"])? {
        let Some(img) = row["img"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let path = local_path(required(&row["url"])?)?;
        if manga_id(&path)? != row["id"].as_u64().ok_or(BAD)?.to_string() {
            return Err(DENIED.into());
        }
        books.push(book(&path, required(&row["name"])?, Some(img))?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) < data["pages"].as_u64().unwrap_or(1),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    genres.extend(field(&doc, ".mt-tag--type")?);
    genres.extend(doc.select(".mt-genres a")?.iter().map(Node::text));
    let src = attr(&doc, ".mt-cover img", "data-src")?.or(attr(&doc, ".mt-cover img", "src")?);
    Ok(BookDetails {
        key,
        title: field(&doc, ".mt-title")?.ok_or(BAD)?,
        genres,
        author: None,
        description: field(&doc, ".mt-desc")?,
        cover_url: cover(src.as_deref()),
        status: field(&doc, ".mt-status a")?,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let url = format!("{SITE}/engine/ajax/controller.php?mod=mgchapters");
    let data = form_query(&url, &format!("news_id={}", manga_id(path)?))?;
    let mut chapters = vec![];
    for row in array(&data["chapters"])?.iter().rev() {
        let id = local_path(required(&row["link"])?)?;
        let num = required(&row["num"])?;
        let name = format!(
            "Том {} Розділ {num} {}",
            row["tom"].as_str().unwrap_or(""),
            row["name"].as_str().unwrap_or("")
        );
        let mut item = chapter(path, &id, &name, num.parse().ok())?;
        item.date_upload = row["date"].as_i64().and_then(|v| v.checked_mul(1000));
        publication.credit(&item, row["team"].as_str());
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
    linked_images(id, ".rd-pages img", &["data-src", "src"], false)
}
