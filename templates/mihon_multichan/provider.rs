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

#[path = "common.rs"]
mod common;
pub use common::{details, validate};
const GALLERY: bool = false;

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
    common::cards(&url, mode)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("table.table_cha tr")?.into_iter().skip(2) {
            let a = row.select_first("a")?.ok_or(BAD)?;
            let title = a.text();
            let raw = a.attr("href").ok_or(BAD)?;
            let url = image(SITE, &raw)?;
            let id = url
                .strip_prefix(SITE)
                .and_then(|v| v.strip_prefix('/'))
                .ok_or(DENIED)?;
            chapters.push(chapter(path, id, &title, common::number(&title))?);
            dates.push(field(&row, "div.date")?.unwrap_or_default());
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    common::full_images(id)
}
