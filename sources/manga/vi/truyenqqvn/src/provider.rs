use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const LIST: Select<'static> = Select {
    id: "list",
    label: "Danh sách",
    options: &[
        ("Truyện hot", "/truyen-hot"),
        ("Truyện mới", "/truyen-moi"),
        ("Truyện full", "/truyen-full"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        LIST.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if matches!(
        path.trim_end_matches('/'),
        "tim-kiem" | "truyen-hot" | "truyen-moi" | "truyen-full" | "the-loai"
    ) {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

fn genre(label: &str) -> ResultOf<String> {
    let doc = document(&format!("{SITE}/"))?;
    for link in doc.select("a[href*='/the-loai/']")? {
        let Ok(path) = href(&link) else { continue };
        let Some(slug) = path
            .strip_prefix("the-loai/")
            .and_then(|s| s.split('/').next())
        else {
            continue;
        };
        if slug == label || link.text().trim() == label {
            work_path(slug, "")?;
            return Ok(format!("/the-loai/{slug}"));
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = local_path(raw)?;
        let slug = path.split('/').next().ok_or(BAD)?;
        validate(slug)?;
        return Ok(one_book(details(slug)?));
    }
    let label = filter_text(filters, "genre");
    let mut route = match mode {
        "popular" => "/truyen-hot".to_owned(),
        "latest" => "/truyen-moi".to_owned(),
        _ if !q.is_empty() => format!("/tim-kiem?s={}", encode(q)),
        _ if !label.is_empty() => genre(label)?,
        _ => LIST.selected(filters)?.unwrap_or("/truyen-hot").into(),
    };
    if n > 1 {
        let join = if route.contains('?') { '&' } else { '?' };
        route.push_str(&format!("{join}page={n}"));
    }
    let doc = document(&format!("{SITE}{route}"))?;
    let mut books = vec![];
    for item in doc.select(".inner .item")? {
        let a = item.select_first(".info h3 a")?.ok_or(BAD)?;
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &a.text(),
            attr(&item, ".cover img", "src")?.as_deref(),
        )?);
    }
    let target = format!("page={}", n + 1);
    let has_next_page = doc.select(".pagination a")?.iter().any(|a| {
        a.attr("href")
            .is_some_and(|s| s.split(['?', '&', '#']).any(|pair| pair == target))
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select(".book-meta .line")? {
        if field(&row, ".title")?.is_some_and(|s| s.starts_with("Tác giả")) {
            author = field(&row, ".result")?.filter(|s| s != "Đang cập nhật");
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1[itemprop=name]")?.ok_or(BAD)?,
        author,
        cover_url: cover(attr(&doc, ".book-info .poster img", "src")?.as_deref()),
        description: field(&doc, "[itemprop=description]")?,
        status: field(&doc, ".label-status")?,
        genres: doc
            .select(".book-meta a[href*='/the-loai/']")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for item in doc.select(".reading-list .item")? {
            let link = item.select_first("a")?.ok_or(BAD)?;
            chapters.push(chapter(path, &href(&link)?, &link.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("img.lazy[data-src]")? {
        urls.push(image(SITE, &img.attr("data-src").ok_or(BAD)?)?);
    }
    if urls.is_empty() && doc.select_first("a[href*='/account/google']")?.is_some() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
