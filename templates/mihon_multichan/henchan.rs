//! Keiyoushi HenChan.kt and Filters.kt (Apache-2.0).
//! Stay on the reviewed site. No blurred-cover rewriting or external galleries.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

#[path = "common.rs"]
mod common;
pub use common::{details, validate};
const GALLERY: bool = true;

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Сортировка",
    options: &[
        ("Популярность", "&n=favdesc"),
        ("Дата", ""),
        ("Алфавит", "&n=abcasc"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![ORDER.definition()]
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let offset = 20 * (n - 1);
    let route = match mode {
        "popular" => format!("manga/newest&n=favdesc?offset={offset}"),
        "latest" => format!("manga/newest?offset={offset}"),
        _ if q.is_empty() => format!(
            "manga/newest{}?offset={offset}",
            ORDER.selected(filters)?.unwrap_or("&n=favdesc")
        ),
        _ => format!(
            "?do=search&subaction=search&story={}&search_start={n}",
            encode(q)
        ),
    };
    common::cards(&route, mode)
}

fn section(path: &str, kind: &str) -> ResultOf<String> {
    validate(path)?;
    Ok(format!(
        "{kind}/{}",
        path.strip_prefix("manga/").ok_or(DENIED)?
    ))
}

fn gallery(link: &Node) -> ResultOf<String> {
    let path = href(link)?;
    validate(&path)?;
    if link.attr("href").is_some_and(|s| s.contains('?')) {
        return Err(DENIED.into());
    }
    Ok(path)
}

fn related(path: &str) -> ResultOf<Vec<ChapterItem>> {
    let page = document(&format!("{SITE}/{path}"))?;
    if attr(&page, "img#cover", "src")?
        .as_deref()
        .is_none_or(common::blurred)
        || page
            .select_first(".content-warning, .access-denied")?
            .is_some()
    {
        return Err(DENIED.into());
    }
    let base = format!("{SITE}/{}", section(path, "related")?);
    let mut url = base.clone();
    let mut visited = std::collections::BTreeSet::new();
    let mut items = Vec::new();
    // Bound the complete list before reversing to the published reading order.
    for n in 1..=6 {
        if !visited.insert(url.clone()) {
            return Err(BAD.into());
        }
        let doc = match document(&url) {
            Ok(doc) => doc,
            Err(e) if n == 1 && e == "source.removed" => {
                let mut row = chapter(path, path, "Chapter", Some(1.0))?;
                if let Some(date) = field(&page, "div.row4_right b")? {
                    upload_dates(std::slice::from_mut(&mut row), &[date]);
                }
                return Ok(vec![row]);
            }
            Err(e) => return Err(e),
        };
        if n == 1 {
            for el in doc.select("#right > div")? {
                if let Some((_, name)) = el.text().split_once(" похожий на ") {
                    let link = doc.select_first("#left > div > a")?.ok_or(BAD)?;
                    let id = gallery(&link)?;
                    if id != path {
                        return Err(DENIED.into());
                    }
                    return Ok(vec![chapter(path, &id, name, Some(1.0))?]);
                }
            }
        }
        for row in doc.select(".related")? {
            if attr(&row, "img", "src")?
                .as_deref()
                .is_some_and(common::blurred)
            {
                continue;
            }
            let a = row.select_first("h2 a")?.ok_or(BAD)?;
            let title = a.attr("title").ok_or(BAD)?;
            let id = gallery(&a)?;
            if items.len() >= 4096 {
                return Err(LIMIT.into());
            }
            items.push(chapter(path, &id, &title, common::number(&title))?);
        }
        let Some(next) = doc
            .select("#pagination_related a")?
            .into_iter()
            .find(|a| a.text().contains("Вперед"))
        else {
            if items.is_empty() {
                return Err(UNSUPPORTED.into());
            }
            items.reverse();
            return Ok(items);
        };
        let target = image(SITE, &next.attr("href").ok_or(BAD)?)?;
        let (parent, query) = target.split_once('?').ok_or(DENIED)?;
        if parent != base {
            return Err(DENIED.into());
        }
        decimal(query.strip_prefix("offset=").ok_or(DENIED)?)?;
        url = target;
    }
    Err(LIMIT.into())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    Ok(ChapterPage {
        chapters: if n == 1 { related(path)? } else { vec![] },
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    common::full_images(&section(id, "online")?)
}
