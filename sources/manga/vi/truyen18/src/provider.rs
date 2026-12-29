use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "doc-truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/doc-truyen/")) {
        let path = format!(
            "doc-truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let page = if n > 1 {
        format!("/page/{n}")
    } else {
        String::new()
    };
    let genre = filter_text(filters, "genre");
    let url = match mode {
        "latest" => format!("{SITE}/moi-cap-nhat{page}"),
        "popular" => format!("{SITE}/xem-nhieu-nhat{page}"),
        _ if !q.trim().is_empty() => format!("{SITE}/search{page}?q={}", encode(q)),
        _ if !genre.is_empty() => {
            work_path(genre, "")?;
            format!("{SITE}/category/{genre}{page}")
        }
        _ => format!("{SITE}/xem-nhieu-nhat{page}"),
    };
    let doc = document(&url)?;
    let mut covers = std::collections::BTreeMap::new();
    for a in doc.select("main a[href^='/doc-truyen']:has(img[src])")? {
        if let Some(src) = attr(&a, "img", "src")? {
            covers.insert(href(&a)?, src);
        }
    }
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select("main a[href^='/doc-truyen']:has(h3)")? {
        let path = href(&a)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(
                &path,
                &field(&a, "h3")?.ok_or(BAD)?,
                covers.get(&path).map(String::as_str),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("link[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    for row in doc.select("main *:has(> span:first-child)")? {
        let Some(label) = field(&row, "span:first-child")? else {
            continue;
        };
        match label.to_lowercase().as_str() {
            "tác giả:" => author = field(&row, "span:first-child + *")?,
            "trạng thái:" => status = field(&row, "span:first-child + *")?,
            _ => {}
        }
    }
    let mut genres = vec![];
    for tag in doc.select("main a[href*='/category/'], main a[href*='/tag/']")? {
        let name = tag.text();
        if !genres.contains(&name) {
            genres.push(name);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "main h1")?.ok_or(BAD)?,
        author,
        status,
        genres,
        cover_url: cover(attr(&doc, "main img[alt][src]", "src")?.as_deref()),
        description: doc
            .select("main p")?
            .iter()
            .map(|p| p.text())
            .find(|s| s.starts_with("Nội dung cập nhật")),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for section in doc.select("main section")? {
        if !section
            .select("h2")?
            .iter()
            .any(|h| h.text().contains("Danh sách chương"))
        {
            continue;
        }
        for a in section.select("a[href*='/chapter-']")? {
            let id = href(&a)?;
            if !seen.insert(id.clone()) {
                continue;
            }
            let title = a
                .attr("title")
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| a.text());
            let label = title.rsplit(" - ").next().ok_or(BAD)?;
            chapters.push(chapter(path, &id, label, None)?);
        }
        break;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let slug = id.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
    let row = crate::next::props(&doc, |v| {
        v["slug"] == slug && required(&v["content"]).is_ok()
    })?;
    let html = Node::parse(required(&row["content"])?)?;
    let mut pages = vec![];
    for img in html.select("img[src]")? {
        let url = image(SITE, &img.attr("src").ok_or(BAD)?)?;
        if !url.ends_with("/bn.png") {
            pages.push(url);
        }
    }
    Ok(Images::Direct(pages))
}
