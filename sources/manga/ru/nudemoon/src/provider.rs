use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("Просмотры", "views"),
        ("Дата", "date"),
        ("Лайки", "like"),
        ("Отзывы", "com"),
        ("Количество страниц", "pages"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Тэги".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")?;
    let (id, tail) = path.split_once('-').ok_or(DENIED)?;
    decimal(id)?;
    if !tail.ends_with(".html") {
        return Err(DENIED.into());
    }
    Ok(())
}

fn title(text: &str) -> &str {
    text.split(" / ")
        .next()
        .unwrap_or(text)
        .split(" №")
        .next()
        .unwrap_or(text)
}

fn next(doc: &Node) -> ResultOf<Option<String>> {
    for a in doc.select("a.small")? {
        if a.text().contains('>') {
            let raw = a.attr("href").ok_or(BAD)?;
            let path = local_path(&raw)?;
            let query = raw
                .split_once('?')
                .map_or(String::new(), |(_, q)| format!("?{q}"));
            return Ok(Some(format!("{SITE}/{path}{query}")));
        }
    }
    Ok(None)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        validate(&path)?;
        let (id, tail) = path.split_once('-').ok_or(BAD)?;
        let path = format!("{id}-online-{}", tail.trim_start_matches("online-"));
        return Ok(one_book(details(&path)?));
    }
    let offset = u64::from(n.saturating_sub(1)) * 30;
    let sort = if mode == "latest" {
        "date"
    } else {
        SORT.selected(filters)?.unwrap_or("views")
    };
    let tags = filter_text(filters, "tags");
    let url = if !q.is_empty() {
        format!("{SITE}/search?stext={}&rowstart={offset}", encode(q))
    } else if !tags.is_empty() {
        let form = document(&format!("{SITE}/tags/"))?;
        let options = form.select("input[name*='tag']")?;
        let mut ids = vec![];
        for term in tags.split(',').map(str::trim) {
            let label = options
                .iter()
                .filter_map(|el| el.attr("value"))
                .find(|s| s.trim() == term)
                .ok_or(UNSUPPORTED)?;
            ids.push(encode(&label.trim().replace(' ', "_")));
        }
        format!("{SITE}/tags/{}&{sort}&rowstart={offset}", ids.join("+"))
    } else {
        format!("{SITE}/all_manga?{sort}&rowstart={offset}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("table.news_pic2")? {
        let Some(link) = card.select_first("a:has(h2)")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            title(&link.text()),
            attr(&card, "a img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: next(&doc)?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    Ok(BookDetails {
        key,
        title: title(&field(&doc, "h1")?.ok_or(BAD)?).into(),
        status: None,
        author: field(&doc, "table.news_pic2 a[href*=mangaka]")?,
        description: field(&doc, ".description")?,
        genres: doc
            .select("table.news_pic2 div.tag-links a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let link = doc
        .select("td.button a")?
        .into_iter()
        .find(|a| a.text().contains("Все главы"));
    let mut chapters = vec![];
    let mut has_next_page = false;
    if let Some(a) = link {
        let raw = a.attr("href").ok_or(BAD)?;
        let query = raw
            .split_once('?')
            .map_or(String::new(), |(_, q)| format!("?{q}"));
        let mut url = format!("{SITE}/{}{query}", href(&a)?);
        for page in 1..=n {
            let list = document(&url)?;
            if page < n {
                url = next(&list)?.ok_or(BAD)?;
                continue;
            }
            has_next_page = next(&list)?.is_some();
            for a in list.select("table.news_pic2 tr[valign=top] a:has(h2)")? {
                let id = href(&a)?;
                validate(&id)?;
                let name = field(&a, "h2")?.ok_or(BAD)?;
                let number = name
                    .split_once('№')
                    .and_then(|(_, s)| s.split_whitespace().next()?.replace('-', ".").parse().ok());
                chapters.push(chapter(path, &id, &name, number)?);
            }
        }
    }
    if n == 1 && chapters.is_empty() && !has_next_page {
        let full = field(&doc, "table td.bg_style1 h1")?.unwrap_or_default();
        let name = full.split_once('/').map_or(full.as_str(), |p| p.1).trim();
        chapters.push(chapter(path, path, &format!("Сингл {name}"), Some(0.0))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "img[title]:not([title=''])[loading='lazy']",
        &["data-src"],
        false,
    )
}
