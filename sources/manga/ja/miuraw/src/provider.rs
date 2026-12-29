use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn clean(text: &str) -> &str {
    text.strip_suffix("(Raw – Free)")
        .or_else(|| text.strip_suffix("(Raw - Free)"))
        .unwrap_or(text)
        .trim()
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.trim_end_matches('/') == "manga/page" {
        return Err(DENIED.into());
    }
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("manga/{slug}/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let segment = if n == 1 {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let url = match mode {
        "latest" => format!("{SITE}/manga/{segment}?orderby=date"),
        "popular" => format!("{SITE}/manga/{segment}?orderby=views"),
        _ => format!("{SITE}/{segment}?s={}&post_type=manga", encode(q)),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".manga-card")? {
        let Some(link) = card.select_first("a.manga-card-thumb")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = field(&card, ".manga-card-title")?.ok_or(BAD)?;
        let thumbnail = attr(&card, ".manga-card-thumb img", "src")?;
        books.push(book(&path, clean(&title), thumbnail.as_deref())?);
    }
    let has_next_page = books.len() >= 40
        && doc
            .select_first(".pagination a:has(i.fa-chevron-right)")?
            .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    Ok(BookDetails {
        key,
        title: clean(&field(&doc, ".md-title")?.ok_or(BAD)?).into(),
        author: field(&doc, ".md-meta-row:has(.fa-user) .md-meta-val")?.filter(|s| s != "更新中"),
        status: field(&doc, ".md-meta-row:has(.fa-rss) .md-meta-val")?,
        genres: doc.select(".md-tag")?.iter().map(Node::text).collect(),
        description: field(&doc, ".md-desc-content")?,
        cover_url: cover(attr(&doc, ".md-cover img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, ".md-chapter-row .md-chapter-name a", |a| {
        Ok(a.text())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select(".reader-page img")? {
        let url = image(SITE, &img.attr("src").ok_or(BAD)?)?;
        let host = origin(&url)?;
        if ![
            SITE,
            "https://rawnaver.com",
            "https://rawzo.net",
            "https://rawxz.cfd",
        ]
        .contains(&host)
        {
            urls.push(url);
        }
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
