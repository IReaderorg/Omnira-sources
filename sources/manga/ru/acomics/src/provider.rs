use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SECTION: Select<'static> = Select {
    id: "section",
    label: "Разделы поиска",
    options: &[
        ("Каталог", "comics"),
        ("Песочница", "sandbox"),
        ("Рекомендуемые", "featured"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SECTION.definition(),
        FilterDef::Text {
            id: "sort".into(),
            label: "Сортировка".into(),
        },
        FilterDef::Text {
            id: "categories".into(),
            label: "Категории".into(),
        },
        FilterDef::Text {
            id: "ratings".into(),
            label: "Возрастная категория".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Тип комикса".into(),
        },
        FilterDef::Text {
            id: "updatable".into(),
            label: "Публикация".into(),
        },
        FilterDef::Text {
            id: "subscribe".into(),
            label: "Подписка".into(),
        },
        FilterDef::Text {
            id: "issue_count".into(),
            label: "Минимум страниц".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let series = path.strip_suffix("/about").ok_or(DENIED)?;
    work_path(series.strip_prefix('~').unwrap_or(series), "")
}

fn criteria(filters: &[FilterValue]) -> ResultOf<String> {
    let doc = document(&format!("{SITE}/comics"))?;
    let mut params = vec![];
    for key in [
        "sort",
        "categories",
        "ratings",
        "type",
        "updatable",
        "subscribe",
    ] {
        let sort = key == "sort";
        let multiple = matches!(key, "ratings" | "categories");
        let class = if key == "ratings" { "age-ratings" } else { key };
        let selector = if sort {
            "select[name=sort] option".to_owned()
        } else {
            format!(".{class} label")
        };
        let mut requested: std::collections::BTreeSet<_> = filter_text(filters, key)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !multiple && requested.len() > 1 {
            return Err(UNSUPPORTED.into());
        }
        let defaults = requested.is_empty();
        for row in doc.select(&selector)? {
            let value = if sort {
                row.attr("value")
            } else {
                attr(&row, "input", "value")?
            };
            let Some(value) = value else { continue };
            let label = row.text();
            let selected = if defaults {
                match key {
                    "sort" => value == "subscr_count",
                    "categories" => false,
                    "ratings" => label.trim() != "NC-17",
                    _ => value == "0",
                }
            } else {
                requested.remove(label.trim()) || requested.remove(value.trim())
            };
            if selected {
                let suffix = if multiple { "%5B%5D" } else { "" };
                params.push(format!("{key}{suffix}={}", encode(value.trim())));
            }
        }
        if !requested.is_empty() {
            return Err(UNSUPPORTED.into());
        }
    }
    let count = filter_text(filters, "issue_count")
        .parse::<i32>()
        .unwrap_or(2)
        .clamp(0, 9999);
    params.push(format!("issue_count={count}"));
    Ok(params.join("&"))
}

fn artwork(node: &Node) -> Option<String> {
    ["data-real-src", "data-src", "src"]
        .into_iter()
        .filter_map(|name| node.attr(name))
        .find_map(|raw| cover(Some(&raw)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = if !q.is_empty() {
        if q.chars().count() < 3 {
            return Err(UNSUPPORTED.into());
        }
        format!("{SITE}/search?keyword={}", encode(q))
    } else if mode == "search" {
        let segment = SECTION.selected(filters)?.unwrap_or("comics");
        format!("{SITE}/{segment}?{}", criteria(filters)?)
    } else {
        let order = if mode == "popular" {
            "subscr_count"
        } else {
            "last_update"
        };
        let mut url = format!("{SITE}/comics?sort={order}");
        for id in 1..=5 {
            url.push_str(&format!("&ratings%5B%5D={id}"));
        }
        url.push_str("&type=0&updatable=0&subscribe=0&issue_count=2");
        url
    };
    if n > 1 {
        let skip = (n - 1).checked_mul(10).ok_or(LIMIT)?;
        url.push_str(&format!("&skip={skip}"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("section.serial-card")? {
        let link = card.select_first("h2 > a")?.ok_or(BAD)?;
        let raw = image(SITE, &link.attr("href").ok_or(BAD)?)?;
        let slug = raw
            .strip_prefix(&format!("{SITE}/"))
            .ok_or(DENIED)?
            .trim_end_matches('/');
        let path = format!("{slug}/about");
        validate(&path)?;
        let cover = card.select_first("a > img")?.as_ref().and_then(artwork);
        books.push(book(&path, &link.text(), cover.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.infinite-scroll")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let article = doc.select_first("article.common-article")?.ok_or(BAD)?;
    let mut authors: Vec<_> = article
        .select("p.serial-about-authors a")?
        .iter()
        .map(Node::text)
        .collect();
    authors.extend(
        article
            .select("p")?
            .iter()
            .map(Node::text)
            .filter(|s| s.contains("Автор оригинала")),
    );
    let complete = article
        .select_first("p.serial-about-badges span.completed")?
        .is_some();
    Ok(BookDetails {
        key,
        title: field(&article, ".page-header-with-menu h1")?.ok_or(BAD)?,
        genres: article
            .select("p.serial-about-badges a.category")?
            .iter()
            .map(Node::text)
            .collect(),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: field(&article, "section.serial-about-text")?,
        status: Some(if complete { "Completed" } else { "Ongoing" }.into()),
        cover_url: attr(&doc, "meta[property='og:image']", "content")?
            .as_deref()
            .and_then(|s| cover(Some(s)))
            .or(article
                .select_first("img.serial-cover, .serial-cover img")?
                .as_ref()
                .and_then(artwork)),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let count = doc
            .select("p:has(b)")?
            .iter()
            .find_map(|p| {
                let text = p.text();
                text.split_once("Количество выпусков:")?
                    .1
                    .trim()
                    .parse::<usize>()
                    .ok()
            })
            .ok_or(BAD)?;
        if count > 4096 {
            return Err(LIMIT.into());
        }
        for number in (1..=count).rev() {
            let id = number.to_string();
            chapters.push(chapter(path, &id, &id, Some(number as f32))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let series = path.strip_suffix("/about").ok_or(DENIED)?;
    let doc = document(&format!("{SITE}/{series}/{}", decimal(id)?))?;
    let node = doc.select_first("img.issue")?.ok_or(DENIED)?;
    let raw = ["data-real-src", "data-src", "src"]
        .into_iter()
        .filter_map(|name| node.attr(name))
        .find(|s| !s.trim().is_empty() && !s.starts_with("data:"))
        .ok_or(DENIED)?;
    let url = image(&format!("{SITE}/{series}"), &raw)?;
    Ok(Images::Direct(vec![url]))
}
