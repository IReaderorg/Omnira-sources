//! Apache-2.0. Keiyoushi extensions-source@79b9d048914d, src/ru/yagamiproject.
//! Only the public GET branches. A reader prompt always ends the lookup.
use crate::{SITE, reader::*, shared::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};
use std::collections::{BTreeMap, BTreeSet};

inputs!(public, page, public_link, at, route, terms);

const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Тип",
    options: &[
        ("Все", ""),
        ("Манга", "manga"),
        ("Манхва", "manhva"),
        ("Веб Манхва", "webtoon"),
        ("Маньхуа", "manhua"),
        ("Артбуки", "artbooks"),
    ],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Категории",
    options: &[
        ("Без категории", ""),
        ("боевые искусства", "боевые искусства"),
        ("гарем", "гарем"),
        ("гендерная интрига", "гендерная интрига"),
        ("дзёсэй", "дзёсэй"),
        ("для взрослых", "для взрослых"),
        ("драма", "драма"),
        ("зрелое", "зрелое"),
        ("исторический", "исторический"),
        ("комедия", "комедия"),
        ("меха", "меха"),
        ("мистика", "мистика"),
        ("научная фантастика", "научная фантастика"),
        ("непристойности", "непристойности"),
        ("постапокалиптика", "постапокалиптика"),
        ("повседневность", "повседневность"),
        ("приключения", "приключения"),
        ("психология", "психология"),
        ("романтика", "романтика"),
        ("сверхъестественное", "сверхъестественное"),
        ("сёдзё", "сёдзё"),
        ("сёнэн", "сёнэн"),
        ("спорт", "спорт"),
        ("сэйнэн", "сэйнэн"),
        ("трагедия", "трагедия"),
        ("ужасы", "ужасы"),
        ("фэнтези", "фэнтези"),
        ("школьная жизнь", "школьная жизнь"),
        ("экшн", "экшн"),
        ("эротика", "эротика"),
        ("этти", "этти"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition(), FORMAT.definition()]
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")?;
    if path.ends_with('/') || path.trim_start_matches("series/").chars().count() < 2 {
        return Err(DENIED.into());
    }
    Ok(())
}
fn public_doc(url: &str) -> ResultOf<Node> {
    let doc = page(url)?;
    if doc
        .select_first("input[name=adult], input[type=password], form[action*='login']")?
        .is_some()
        || doc
            .select(".info")?
            .iter()
            .any(|info| info.text().to_ascii_lowercase().contains("mature contents"))
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn listing(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<String> {
    if mode == "latest" {
        return Ok(format!("{SITE}/latest/{n}"));
    }
    if !q.is_empty() {
        return Ok(format!("{SITE}/reader/search/?s={}&p={n}", encode(q)));
    }
    if mode == "search" {
        let suffix = if n > 1 {
            format!("/{n}")
        } else {
            String::new()
        };
        if let Some(tag) = CATEGORY.selected(f)?.filter(|v| !v.is_empty()) {
            return Ok(format!("{SITE}/tags/{}{suffix}", encode(tag)));
        }
        if let Some(format) = FORMAT.selected(f)?.filter(|v| !v.is_empty()) {
            return Ok(format!("{SITE}/{format}{suffix}"));
        }
    }
    Ok(format!("{SITE}/list-new/{n}"))
}
fn label(a: &Node) -> String {
    a.attr("title")
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| a.text())
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        let raw = public_link(q, &[])?.split('?').next().ok_or(DENIED)?;
        let slug = raw
            .strip_prefix("series/")
            .and_then(|tail| tail.split('/').next())
            .ok_or(DENIED)?;
        let key = format!("series/{slug}");
        validate(&key)?;
        return if n == 1 {
            Ok(one_book(details(&key)?))
        } else {
            Ok(BookPage {
                books: vec![],
                has_next_page: false,
            })
        };
    }
    let url = listing(mode, q, n, f)?;
    let doc = public_doc(&url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in doc.select(".list .group")? {
        let a = row.select_first(".title a")?.ok_or(BAD)?;
        let route = route(&url, &a.attr("href").ok_or(BAD)?)?;
        let key = route.trim_end_matches('/');
        validate(key)?;
        if !seen.insert(key.to_owned()) {
            continue;
        }
        let names = label(&a);
        let title = names.split(" / ").min().ok_or(BAD)?;
        let art = attr(&row, ".cover_mini > img", "src")?
            .and_then(|src| at(&url, &src).ok())
            .map(|s| s.replace("thumb_", ""));
        books.push(book(key, title, art.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".panel_nav .button > a:last-child")?
            .is_some(),
    })
}

fn series(path: &str) -> ResultOf<(Node, String)> {
    let doc = public_doc(&format!("{SITE}/{path}/"))?;
    let head = field(&doc, "title")?.ok_or(BAD)?;
    let title = head
        .split(" :: Yagami")
        .next()
        .ok_or(BAD)?
        .split(" :: ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .min()
        .ok_or(BAD)?
        .to_owned();
    Ok((doc, title))
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = series(path)?;
    let mut details = BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        cover_url: cover(
            attr(&doc, ".cover img", "src")?
                .and_then(|s| at(&format!("{SITE}/{path}/"), &s).ok())
                .as_deref(),
        ),
        status: None,
        author: None,
        description: None,
        genres: vec![],
    };
    let info = doc.select_first(".large.comic .info")?.ok_or(BAD)?;
    for item in info.select("li")? {
        let text = item.text();
        let Some((key, value)) = text.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "Автор(ы)" => {
                details.author = value
                    .split(" / ")
                    .filter(|v| *v != "N/A")
                    .min()
                    .map(str::to_owned)
            }
            "Статус перевода" => details.status = Some(value.into()),
            "Жанры" => {
                details.genres = value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            }
            "Описание" => details.description = Some(value.into()),
            _ => {}
        }
    }
    Ok(details)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let (doc, title) = series(path)?;
    let url = format!("{SITE}/{path}/");
    let mut publication = Publication::titled(&title);
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut routes = serde_json::Map::new();
    for row in doc.select(".list .element")? {
        let a = row.select_first(".title a")?.ok_or(BAD)?;
        let route = route(&url, &a.attr("href").ok_or(BAD)?)?;
        let id = route.trim_end_matches('/');
        let title = label(&a);
        let number = title
            .split(':')
            .next()
            .and_then(|prefix| prefix.rsplit([' ', '№', '#']).next())
            .and_then(|v| v.parse().ok())
            .or_else(|| id.rsplit('/').next()?.parse().ok());
        let item = chapter(path, id, &title, number)?;
        let team = terms(&row, ".meta_r a")?.join(", ");
        publication.credit(&item, Some(&team));
        dates.push(
            field(&row, ".meta_r")?
                .and_then(|s| day_first(s.rsplit(", ").next()?))
                .unwrap_or_default(),
        );
        if routes.insert(id.to_owned(), Value::String(route)).is_some() {
            return Err(BAD.into());
        }
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    publication.current_index = Some(Value::Object(routes));
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

fn page_image(doc: &Node, url: &str) -> ResultOf<String> {
    let mut src = attr(doc, "#page img", "src")?.ok_or(BAD)?;
    if src.contains("string(1)") {
        src = attr(doc, "#get_download", "href")?.ok_or(BAD)?;
    }
    at(url, &src)
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let chapter = required(&selection.index()?[id])?;
    let url = format!("{SITE}/{chapter}");
    let doc = public_doc(&url)?;
    let strips = doc.select(".web_pictures img.web_img")?;
    if !strips.is_empty() {
        return direct(
            strips
                .iter()
                .map(|img| at(&url, &img.attr("src").ok_or(BAD)?))
                .collect::<ResultOf<Vec<_>>>()?,
        );
    }
    // Only fetch the selected page. Rebuild this table from the chapter on
    // each resolver invocation, including the consent checks above.
    let mut pages = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for a in doc.select(".dropdown li a")? {
        let label = a.text();
        let number = label
            .trim()
            .strip_prefix("Стр. ")
            .unwrap_or(label.trim())
            .parse::<u32>()
            .map_err(|_| BAD)?;
        let page = route(&url, &a.attr("href").ok_or(BAD)?)?;
        if !seen.insert(page.clone()) || pages.insert(number, page).is_some() {
            return Err(BAD.into());
        }
    }
    if pages.is_empty() {
        return Err(BAD.into());
    }
    if pages.len() > 1024 {
        return Err(LIMIT.into());
    }
    let pages = pages.into_values().collect::<Vec<_>>();
    Ok(Images::Paged(
        pages.len(),
        Box::new(move |n| {
            let target = format!(
                "{SITE}/{}",
                pages.get(n.checked_sub(1).ok_or(BAD)?).ok_or(BAD)?
            );
            if target == url {
                return page_image(&doc, &url);
            }
            page_image(&public_doc(&target)?, &target)
        }),
    ))
}
