//! Keiyoushi MultiChan.kt and MangaChan/YaoiChan registrations.
//! Use only the reviewed default. A newly advertised host needs its own grant.
use crate::{GENRES, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус",
    options: &[
        ("Все", ""),
        ("Перевод завершен", "all_done"),
        ("Выпуск завершен", "end"),
        ("Онгоинг", "ongoing"),
        ("Новые главы", "new_ch"),
    ],
};
const ORDER: Select<'static, usize> = Select {
    id: "order",
    label: "Сортировка",
    options: &[("Популярность", 1), ("Дата", 0), ("Имя", 2), ("Главы", 3)],
};
const DIRECTION: Select<'static, bool> = Select {
    id: "ascending",
    label: "Порядок",
    options: &[("По убыванию", false), ("По возрастанию", true)],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        ORDER.definition(),
        DIRECTION.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Тэги".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Исключить".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix("manga/")
        .and_then(|s| s.strip_suffix(".html"))
        .ok_or(DENIED)?;
    if slug.is_empty()
        || slug.len() > 300
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(a: &Node) -> ResultOf<String> {
    let raw = a.attr("href").ok_or(BAD)?;
    let url = image(SITE, &raw)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}

fn filtered(offset: u32, filters: &[FilterValue]) -> ResultOf<String> {
    let status = STATUS.selected(filters)?.unwrap_or_default();
    let sort = ORDER.selected(filters)?.unwrap_or(1);
    let asc = DIRECTION.selected(filters)?.unwrap_or(false);
    let mut tokens = vec![];
    for filter in filters
        .iter()
        .filter(|f| matches!(f.id.as_str(), "tags" | "exclude"))
    {
        let sign = if filter.id == "exclude" { "-" } else { "" };
        for tag in filter
            .value
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let (_, id) = GENRES
                .iter()
                .find(|(name, id)| tag == *name || tag == *id)
                .ok_or(UNSUPPORTED)?;
            tokens.push(format!("{sign}{}", encode(id)));
        }
    }
    let tags = tokens.join("+");
    if asc && sort == 0 {
        return Ok(if tags.is_empty() {
            format!("manga/new/{status}?offset={offset}")
        } else {
            format!("tags/{status}/{tags}/?offset={offset}")
        });
    }
    let path = if tags.is_empty() {
        if asc {
            [
                "manga/new",
                "manga/new&n=favasc",
                "manga/new&n=abcdesc",
                "manga/new&n=chasc",
            ][sort]
        } else {
            ["manga/new&n=dateasc", "mostfavorites", "catalog", "sortch"][sort]
        }
        .to_string()
    } else {
        let order = if asc {
            ["", "&n=favasc", "&n=abcdesc", "&n=chasc"][sort]
        } else {
            ["&n=dateasc", "&n=favdesc", "&n=abcasc", "&n=chdesc"][sort]
        };
        format!("tags/{tags}{order}")
    };
    Ok(format!("{path}?offset={offset}&status={status}"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        validate(path)?;
        if n == 1 {
            let data = details(path)?;
            books.push(BookItem {
                key: data.key,
                title: data.title,
                author: data.author,
                cover_url: data.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let offset = 20 * (n - 1);
    let url = match mode {
        "popular" => format!("mostfavorites?offset={offset}"),
        "latest" => format!("manga/new?offset={offset}"),
        _ if q.is_empty() => filtered(offset, filters)?,
        _ => format!(
            "?do=search&subaction=search&story={}&search_start={n}",
            encode(q)
        ),
    };
    let doc = document(&format!("{SITE}/{url}"))?;
    for card in doc.select("div.content_row")? {
        let path = local(&card.select_first("h2 > a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let img = card.select_first("img")?.and_then(|el| el.attr("src"));
        books.push(book(
            &path,
            &card.attr("title").ok_or(BAD)?,
            img.as_deref(),
        )?);
    }
    let has_next_page = doc.select("a")?.iter().any(|a| {
        let text = a.text();
        text.contains("Вперед") || (mode == "search" && text.contains("Далее"))
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut info = std::collections::BTreeMap::new();
    for row in doc.select("#info_wrap .row, #info_wrap tr")? {
        if let (Some(label), Some(value)) =
            (row.select_first(".item")?, row.select_first(".item2")?)
        {
            info.insert(label.text(), value.text());
        }
    }
    let mut genres = info.remove("Тип").into_iter().collect::<Vec<_>>();
    genres.extend(
        doc.select(".sidetags ul a:last-child")?
            .iter()
            .map(Node::text),
    );
    let src = doc.select_first("img#cover")?.and_then(|el| el.attr("src"));
    let status = info.get("Загружено").and_then(|s| {
        if s.contains("перевод завершен") {
            Some("Completed".into())
        } else if s.contains("перевод продолжается") {
            Some("Ongoing".into())
        } else {
            None
        }
    });
    Ok(BookDetails {
        key,
        title: doc
            .select_first("title")?
            .ok_or(BAD)?
            .text()
            .split(" »")
            .next()
            .ok_or(BAD)?
            .into(),
        cover_url: cover(src.as_deref()),
        author: info.remove("Автор"),
        genres,
        status,
        description: doc.select_first("div#description")?.map(|el| el.text()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("table.table_cha tr")?.into_iter().skip(2) {
            let a = row.select_first("a")?.ok_or(BAD)?;
            let title = a.text();
            let lower = title.to_lowercase();
            let num = ["глава ", "часть "].iter().find_map(|tag| {
                lower
                    .split_once(tag)?
                    .1
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()
            });
            chapters.push(chapter(path, &local(&a)?, &title, num)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let body = fetch(&format!("{SITE}/{id}"), false)?;
    let tail = body.split_once("\"fullimg\":[").ok_or(BAD)?.1;
    let values = tail
        .split_once(']')
        .ok_or(BAD)?
        .0
        .trim()
        .trim_end_matches(',');
    let pages: Vec<String> = serde_json::from_str(&format!("[{values}]")).map_err(|_| BAD)?;
    Ok(Images::Direct(
        pages
            .iter()
            .map(|s| image(SITE, s))
            .collect::<ResultOf<_>>()?,
    ))
}
