use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const UPDATES: Select<'static> = Select {
    id: "updates",
    label: "อัพเดท",
    options: &[("การ์ตูนล่าสุด", ""), ("การ์ตูน 18+", "h-manga-update/")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![UPDATES.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn series(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    let slug = path
        .strip_prefix("manga/")
        .ok_or(DENIED)?
        .split('/')
        .next()
        .ok_or(BAD)?;
    let path = format!("manga/{slug}/");
    validate(&path)?;
    Ok(path)
}

const LINKS: &str = "table.table tbody tr td a[href]";
const PAGES: &str = ".reader-content .post-content img[src]";

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = [SITE, "https://kingsmanga.net"]
        .iter()
        .find_map(|host| q.strip_prefix(*host)?.strip_prefix('/'))
    {
        let raw = local_path(path)?;
        let path = if raw.starts_with("manga/") {
            series(&raw)?
        } else {
            let doc = document(&format!("{SITE}/{raw}"))?;
            series(&href(
                &doc.select_first("#breadcrumbs a[rel~='category']")?
                    .ok_or(BAD)?,
            )?)?
        };
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if !q.is_empty() {
        let (categories, total) = wordpress_posts(&format!(
            "{SITE}/wp-json/wp/v2/categories?search={}&per_page=24&page={n}&_fields=name%2Clink",
            encode(q)
        ))?;
        for row in array(&categories)? {
            let title = Node::parse(&format!("<p>{}</p>", required(&row["name"])?))?;
            books.push(book(
                &series(required(&row["link"])?)?,
                &field(&title, "p")?.ok_or(BAD)?,
                None,
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: n < total,
        });
    }
    let hot = mode == "popular";
    let route = match mode {
        "popular" => "hot-manga/",
        "latest" => "",
        _ => UPDATES.selected(filters)?.unwrap_or(""),
    };
    let page = if n == 1 || hot {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let doc = document(&format!("{SITE}/{route}{page}"))?;
    let selector = if hot {
        "#manga .list-group a[href*='/manga/']"
    } else {
        ".post-body-alignment"
    };
    let mut seen = std::collections::BTreeSet::new();
    for el in doc.select(selector)? {
        let bg = attr(&el, ".home-box[data-bg]", "data-bg")?;
        let src = bg.as_deref().and_then(|s| {
            s.split_once("url(")?
                .1
                .rsplit_once(')')
                .map(|(url, _)| url.trim_matches(['\'', '"']))
        });
        let link = if hot {
            el
        } else {
            el.select_first("a.post-footer-category")?.ok_or(BAD)?
        };
        let path = series(&href(&link)?)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &link.text(), src)?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: !hot && doc.select_first(".wp-pagenavi a.nextpostslink")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut description = None;
    for panel in doc.select(".panel-danger .panel-danger")? {
        if field(&panel, ".panel-heading")?.is_some_and(|s| s.starts_with("เรื่องย่อ"))
        {
            description = field(&panel, ".panel-body")?.filter(|s| !s.starts_with("ไม่มีเรื่องย่อ"));
            break;
        }
    }
    let cover_url = if let Some(a) = doc.select_first(LINKS)? {
        let first = document(&format!("{SITE}/{}", href(&a)?))?;
        cover(attr(&first, PAGES, "src")?.as_deref())
    } else {
        None
    };
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.title-heading-left")?.ok_or(BAD)?,
        description,
        cover_url,
        genres: vec![],
        status: None,
        author: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, LINKS, |a| {
        let text = a.text();
        Ok(text.strip_prefix("อ่าน").unwrap_or(&text).trim().into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, PAGES, &["src"], false)
}
