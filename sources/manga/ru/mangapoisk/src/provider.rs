use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("Популярность", "popular"),
        ("Год", "year"),
        ("Алфавит", "name"),
        ("Дата добавления", "published_at"),
        ("Дата обновления", "last_chapter_at"),
        ("Количество глав", "chapters_count"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        FilterDef::Text {
            id: "translated".into(),
            label: "Статус".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры +".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Жанры −".into(),
        },
    ]
}

const STATUS: &[(&str, &str)] = &[("Выпускается", "0"), ("Завершена", "1")];
const GENRES: &[(&str, &str)] = &[
    ("Арт", "7332"),
    ("Боевик", "3"),
    ("Боевые искусства", "31"),
    ("Вампиры", "10"),
    ("Гарем", "29"),
    ("Гендерная интрига", "172"),
    ("Героическое фэнтези", "30"),
    ("Детектив", "121"),
    ("Дзёсэй", "230"),
    ("Додзинси", "1785"),
    ("Драма", "6"),
    ("Игра", "105"),
    ("Исэкай", "8120"),
    ("Исторя", "123"),
    ("Киберпанк", "355"),
    ("Комедия", "4"),
    ("Кодомо", "1789"),
    ("Махо-сёдзё", "1472"),
    ("Меха", "356"),
    ("Музыка", "34948"),
    ("Научная фантастика", "171"),
    ("Образование", "987"),
    ("Омегаверс", "7514"),
    ("Пародия", "34402"),
    ("Повседневность", "18"),
    ("Повседневность", "10163"),
    ("Постапокалиптика", "310"),
    ("Постапокалиптика", "44805"),
    ("Приключения", "1"),
    ("Психология", "38"),
    ("Романтика", "2"),
    ("Самурайский боевик", "916"),
    ("Сверхъестественное", "5"),
    ("Сёдзё", "57"),
    ("Сёдзё-ай", "147"),
    ("Сёнэн", "8"),
    ("Сэйнэн", "12"),
    ("Спорт", "160"),
    ("Триллер", "120"),
    ("Трагедия", "122"),
    ("Уся", "10128"),
    ("Ужасы", "260"),
    ("Фэнтези", "7"),
    ("Школа", "11"),
    ("Щанься", "9321"),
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
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let search = !q.is_empty();
    let url = if search {
        format!("{SITE}/search?q={}&page={n}", encode(q))
    } else {
        let sort = if mode == "latest" {
            "last_chapter_at"
        } else {
            SORT.selected(filters)?.unwrap_or("popular")
        };
        let asc = DIRECTION.selected(filters)? == Some("asc");
        let sign = if asc == matches!(sort, "name" | "popular") {
            "-"
        } else {
            ""
        };
        let mut url = format!("{SITE}/manga?sortBy={sign}{sort}");
        for (key, param, options) in [
            ("translated", "translated", STATUS),
            ("genres", "genres", GENRES),
            ("exclude", "genres-exclude", GENRES),
        ] {
            let values = codes(filter_text(filters, key), options)?;
            if !values.is_empty() {
                url.push_str(&format!(
                    "&{param}={}",
                    encode(&format!("[{}]", values.join(",")))
                ));
            }
        }
        format!("{url}&page={n}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select(if search {
        "article.card"
    } else {
        ".manga-card"
    })? {
        let Some(link) = row.select_first(if search { "a.card-about" } else { "a" })? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = if search {
            field(&row, "div.post-description p.card-title")?.or(field(&row, "a > h2.entry-title")?)
        } else {
            link.attr("title")
        };
        let Some(title) = title.filter(|s| !s.is_empty()) else {
            continue;
        };
        let src = attr(&row, "a > img", "data-src")?.or(attr(&row, "a > img", "src")?);
        books.push(book(&path, &title, src.as_deref())?);
    }
    let has_next_page = if search {
        doc.select_first("ul.pagination li a[aria-label*='Вперёд']:not([aria-disabled=true])")?
            .is_some()
    } else {
        doc.select("ul li:has(a)")?
            .iter()
            .any(|el| el.text().contains("Вперёд"))
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let card = doc.select_first("div.card:has(header)")?.ok_or(BAD)?;
    let mut genres = vec![];
    let mut status = None;
    for span in card.select("span")? {
        let text = span.text();
        if text.starts_with("Жанр:") {
            genres = span.select("a")?.iter().map(|a| a.text()).collect();
        }
        if text.starts_with("Статус:") {
            status = Some(text);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&card, ".text-base span")?.ok_or(BAD)?,
        author: None,
        genres,
        status,
        description: field(&card, ".manga-description")?,
        cover_url: cover(attr(&card, "img.w-full", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}?tab=chapters"))?;
    if doc.select(".text-md")?.iter().any(|el| {
        el.text()
            .contains("Главы удалены по требованию правообладателя")
    }) {
        return Err(DENIED.into());
    }
    let suffix = if n > 1 {
        format!("?page={n}")
    } else {
        String::new()
    };
    let list = document(&format!(
        "{SITE}/{}/chaptersList{suffix}",
        path.trim_end_matches('/')
    ))?;
    let mut chapters = vec![];
    for row in list.select(".chapter-item")? {
        let Some(label) = field(&row, "span.chapter-title")? else {
            continue;
        };
        let Some(a) = row.select_first("a")? else {
            continue;
        };
        let lower = label.to_lowercase();
        let number = lower
            .split_once("глава ")
            .and_then(|p| p.1.split_whitespace().next()?.parse().ok());
        chapters.push(chapter(path, &href(&a)?, &a.text(), number)?);
    }
    let has_next_page = list
        .select("li.page-item")?
        .iter()
        .any(|e| e.text().parse::<u32>().is_ok_and(|p| p > n));
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let html = fetch(&format!("{SITE}/{id}"), false)?;
    if html.contains("text-error-500-400-token") {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&html)?;
    let mut urls = vec![];
    for img in doc.select("img.page-image")? {
        let src = img
            .attr("data-src")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        urls.push(image(SITE, &src)?);
    }
    Ok(Images::Direct(urls))
}
