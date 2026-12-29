use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Tình trạng",
    options: &[("Tất cả", ""), ("Hoàn thành", "full")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[("Mới nhất", "new"), ("Cũ nhất", "old")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

fn open(url: &str) -> ResultOf<Node> {
    let doc = document(url)?;
    if doc
        .select("script")?
        .iter()
        .any(|el| el.text().contains("wsidchk"))
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn thumbnail(card: &Node, selector: &str) -> ResultOf<Option<String>> {
    if let Some(src) = attr(card, selector, "src")? {
        return Ok(Some(src));
    }
    Ok(attr(card, selector, "srcset")?.and_then(|v| {
        v.rsplit(',')
            .next()?
            .split_whitespace()
            .next()
            .map(str::to_owned)
    }))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(DENIED)?;
        let path = format!("{slug}/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = if mode == "popular" {
        format!("{SITE}/")
    } else if !q.is_empty() {
        format!("{SITE}/?s={}&paged={n}", encode(q))
    } else {
        let genre = filter_text(filters, "genre");
        let page = if n > 1 {
            format!("/page/{n}")
        } else {
            String::new()
        };
        let sort = SORT.selected(filters)?.unwrap_or("new");
        if genre.is_empty() {
            let suffix = if STATUS.selected(filters)? == Some("full") {
                "&filter=full"
            } else {
                ""
            };
            format!("{SITE}/kho-truyen{page}?sort={sort}{suffix}")
        } else {
            let doc = open(&format!("{SITE}/"))?;
            let a = doc
                .select(".dropdown-mega .dropdown-menu a[href*='/category/']")?
                .into_iter()
                .find(|a| a.text() == genre)
                .ok_or(UNSUPPORTED)?;
            let path = href(&a)?;
            work_path(&path, "category/")?;
            format!("{SITE}/{}{page}?sort={sort}", path.trim_end_matches('/'))
        }
    };
    let doc = open(&url)?;
    let cards = if mode == "popular" {
        ".td-hot-slider .comic-card"
    } else {
        ".row-cols-2 .col, .row .col"
    };
    let mut books = vec![];
    for row in doc.select(cards)? {
        let card = if row.attr("onclick").is_some() {
            row
        } else if let Some(a) = row.select_first("[onclick]")? {
            a
        } else {
            continue;
        };
        let action = card.attr("onclick").unwrap_or_default();
        let raw = action
            .split_once("location.href='")
            .and_then(|(_, v)| v.split_once('\''))
            .map(|(v, _)| v.to_owned())
            .or(attr(&card, "a[href]", "href")?);
        let (Some(raw), Some(title)) = (raw, field(&card, "h3")?) else {
            continue;
        };
        let path = local_path(&raw)?;
        validate(&path)?;
        books.push(book(&path, &title, thumbnail(&card, "img")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular" && doc.select_first("ul.page-numbers a.next")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = open(&key)?;
    let mut people = vec![];
    let mut status = None;
    for block in doc.select("main .row.g-3 > [class*='col-']")? {
        let label = field(&block, ".small")?.unwrap_or_default();
        let Some(value) = field(&block, "a, strong")? else {
            continue;
        };
        if label.contains("Tình trạng") {
            status = Some(value);
        } else if ["Tác giả", "Họa sĩ", "Artist"]
            .iter()
            .any(|key| label.contains(key))
        {
            people.push(value);
        }
    }
    let mut description = None;
    for block in doc.select("main *:has(> h3 + div)")? {
        let rows = block.select(":scope > *")?;
        for pair in rows.windows(2) {
            if pair[0].text().contains("Tóm tắt nội dung") {
                description = Some(pair[1].text());
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "main h1")?.ok_or(BAD)?,
        status,
        description,
        author: (!people.is_empty()).then(|| people.join(", ")),
        genres: doc
            .select("main a.badge[href*='/category/']")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(thumbnail(&doc, "main img.wp-post-image")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = open(&format!("{SITE}/{path}"))?;
        for a in doc
            .select("#chapter-list-container a.chap-item")?
            .into_iter()
            .rev()
        {
            let name = field(&a, "span")?.unwrap_or_else(|| a.text());
            chapters.push(chapter(path, &href(&a)?, &name, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = open(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select(".td-chap-images img, #chapter-content-text img")? {
        if let Some(src) = img
            .attr("src")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("data-src"))
        {
            urls.push(image(SITE, &src)?);
        }
    }
    Ok(Images::Direct(urls))
}
