use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const LISTS: Select<'static, &'static [&'static str]> = Select {
    id: "list",
    label: "作品",
    options: &[
        ("すべて", &["series/", "completion/", "shortstory/"]),
        ("連載中の作品", &["series/"]),
        ("過去の作品", &["completion/"]),
        ("1話読み切り漫画", &["shortstory/"]),
    ],
};
const PAGES: &str = "div.page__detail__vertical img[src*='//cdn.']";

pub fn filters() -> Vec<FilterDef> {
    vec![LISTS.definition()]
}

fn series(path: &str) -> ResultOf<&str> {
    let (name, file) = path.split_once('/').ok_or(DENIED)?;
    let suffix = file
        .strip_prefix("index")
        .and_then(|s| s.strip_suffix(".html"))
        .ok_or(DENIED)?;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
        || !suffix.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(DENIED.into());
    }
    Ok(name)
}

pub fn validate(path: &str) -> ResultOf<()> {
    series(path).map(|_| ())
}

fn canonical(raw: &str) -> ResultOf<String> {
    let path = raw
        .strip_prefix(SITE)
        .unwrap_or(raw)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    let (name, rest) = path.split_once('/').ok_or(DENIED)?;
    let file = if rest.starts_with("index") {
        rest
    } else {
        "index.html"
    };
    let canonical = format!("{name}/{file}");
    validate(&canonical)?;
    Ok(canonical)
}

fn listing(route: &str, q: &str, books: &mut Vec<BookItem>) -> ResultOf<()> {
    let doc = document(&format!("{SITE}/{route}"))?;
    let css = if route.is_empty() {
        "article.newrelease li a"
    } else {
        "article li a"
    };
    for a in doc.select(css)? {
        let Some(title) = a.select_first("strong")?.map(|el| el.text()) else {
            continue;
        };
        let Some(raw) = a.select_first("img")?.and_then(|el| el.attr("src")) else {
            continue;
        };
        if title.to_lowercase().contains(&q.to_lowercase()) {
            let path = canonical(&a.attr("href").ok_or(BAD)?)?;
            books.push(book(&path, &title, Some(&raw))?);
        }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let lists = LISTS.selected(filters)?.unwrap_or(LISTS.options[0].1);
    let mut has_next_page = false;
    if mode == "latest" {
        if n == 1 {
            listing("", "", &mut books)?;
        }
    } else if q.is_empty() {
        if let Some(route) = lists.get(n as usize - 1) {
            listing(route, q, &mut books)?;
            has_next_page = (n as usize) < lists.len();
        }
    } else if n == 1 && q.starts_with(&format!("{SITE}/")) {
        let row = details(&canonical(q)?)?;
        books.push(BookItem {
            key: row.key,
            title: row.title,
            author: row.author,
            cover_url: row.cover_url,
        });
    } else if n == 1 {
        for route in lists {
            listing(route, q, &mut books)?;
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let header = doc.select_first("header.header")?.ok_or(BAD)?;
    let banner = header.select_first("img")?.and_then(|el| el.attr("src"));
    let listing = if banner.is_some() {
        "series"
    } else {
        "shortstory"
    };
    let list = document(&format!("{SITE}/{listing}/"))?;
    let card = list
        .select("article a[href]")?
        .into_iter()
        .find(|a| a.attr("href").and_then(|s| canonical(&s).ok()).as_deref() == Some(path));
    let done = banner.is_none()
        || card.is_none()
        || doc
            .select("section.page__read dt")?
            .iter()
            .any(|el| el.text().contains("最終話"));
    let marker = format!("/{}_", series(path)?);
    let mut thumb = doc
        .select("div.pickup__image img")?
        .iter()
        .filter_map(|el| el.attr("src"))
        .find(|s| s.contains(&marker))
        .or(banner);
    let mut description = doc
        .select_first("section.page__message p")?
        .map(|el| el.text());
    if let Some(card) = card {
        if thumb.is_none() {
            thumb = card.select_first("img")?.and_then(|el| el.attr("src"));
        }
        if description.is_none() {
            description = card.select_first("dd")?.map(|el| el.text());
        }
    }
    Ok(BookDetails {
        key,
        title: header.select_first("h2")?.ok_or(BAD)?.text(),
        author: header.select_first("p strong")?.map(|el| el.text()),
        description,
        status: Some(if done { "Completed" } else { "Ongoing" }.into()),
        genres: vec![],
        cover_url: cover(thumb.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let name = series(path)?;
        for link in doc.select("section.page__read a[href]")? {
            let href = link.attr("href").ok_or(BAD)?;
            let file = href.rsplit('/').next().ok_or(BAD)?;
            if href.starts_with("http") && !href.starts_with(&format!("{SITE}/{name}/")) {
                continue;
            }
            let Some(stem) = file.strip_suffix(".html") else {
                continue;
            };
            let number = stem.split_once('_').and_then(|(a, b)| {
                if !b.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                a.parse::<u32>().ok()
            });
            if number.is_none() && !stem.starts_with("index") && !stem.starts_with("sp") {
                continue;
            }
            if !stem.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(DENIED.into());
            }
            let label = link
                .select("dt, dd")?
                .iter()
                .map(Node::text)
                .collect::<Vec<_>>()
                .join(" ");
            chapters.push(chapter(path, file, &label, number.map(|num| num as f32))?);
        }
        if chapters.is_empty() && doc.select_first(PAGES)?.is_some() {
            let title = doc
                .select_first("header.header h3")?
                .map(|el| el.text())
                .unwrap_or_else(|| "読み切り".into());
            chapters.push(chapter(
                path,
                path.split_once('/').ok_or(BAD)?.1,
                &title,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{}/{id}", series(path)?))?;
    let mut urls = vec![];
    for node in doc.select(PAGES)? {
        urls.push(image(SITE, &node.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
