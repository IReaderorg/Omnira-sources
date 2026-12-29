use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "状态",
    options: &[("全部", "0"), ("连载", "1"), ("完结", "2")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("最新", "id"), ("热门", "hits"), ("更新", "addtime")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "题材".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with(".html") {
        return Err(DENIED.into());
    }
    work_path(path, "comic/")
}

fn genre(name: &str) -> ResultOf<String> {
    if name.is_empty() {
        return Ok("0".into());
    }
    for link in document(&format!("{SITE}/category/"))?.select("a.filter-tag")? {
        let path = href(&link)?;
        let slug = path.rsplit('/').next().ok_or(BAD)?;
        if name == slug || link.text().trim() == name {
            work_path(slug, "")?;
            return Ok(slug.into());
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = local_path(raw)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut route = match mode {
        "popular" => "category/order/hits".to_owned(),
        "latest" => "category/order/addtime".to_owned(),
        _ if matches!(q, "." | "..") => return Err(UNSUPPORTED.into()),
        _ if !q.is_empty() => format!("search/{}", encode(q)),
        _ => {
            let genre = genre(filter_text(filters, "genre"))?;
            let status = STATUS.selected(filters)?.unwrap_or("0");
            let sort = SORT.selected(filters)?.unwrap_or("id");
            format!("category/tags/{genre}/finish/{status}/order/{sort}")
        }
    };
    if n > 1 {
        route.push_str(&format!("/page/{n}"));
    }
    let doc = document(&format!("{SITE}/{route}"))?;
    let mut books = vec![];
    for card in doc.select(".comic-card")? {
        let link = card.select_first("a.comic-card__link")?.ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, ".comic-card__title")?.ok_or(BAD)?,
            attr(&link, "img.comic-card__image", "data-src")?.as_deref(),
        )?);
    }
    let has_next_page = doc.select(".pagination-wrapper a")?.iter().any(|a| {
        let text = a.text();
        text.contains("下一页") || text.contains('>')
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select(".mint-work-info p")?;
    let author = info
        .first()
        .map(|p| p.text().trim_end_matches(" 著").to_owned());
    let mut status = None;
    let mut genres = vec![];
    if let Some(row) = info.get(1) {
        status = field(row, ".mint-tag")?;
        genres.extend(
            row.text()
                .split_whitespace()
                .filter(|s| Some(*s) != status.as_deref())
                .map(str::to_owned),
        );
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "#mintWorkTitle")?.ok_or(BAD)?,
        author,
        genres,
        status,
        description: field(&doc, "#mintIntroPanel > div")?,
        cover_url: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let links = document(&format!("{SITE}/{path}"))?.select(".mint-chapter-grid a")?;
        for (i, a) in links.iter().enumerate() {
            let title = a.text();
            if !title.contains("APP") {
                chapters.push(chapter(
                    path,
                    &href(a)?,
                    &title,
                    Some((links.len() - i) as f32),
                )?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let body = fetch(&format!("{SITE}/{id}"), false)?;
    let prefix = body.get(..10240).unwrap_or(&body);
    for delimiter in ["replace(\"", "replace('"] {
        if let Some((_, raw)) = prefix.split_once(delimiter) {
            let target = raw.split(['"', '\'']).next().ok_or(BAD)?;
            if !target.starts_with("https://") {
                continue;
            }
            if origin(target)? != SITE {
                return Err(DENIED.into());
            }
            return pages(&document(target)?);
        }
    }
    pages(&Node::parse(&body)?)
}

fn pages(doc: &Node) -> ResultOf<Images> {
    let mut urls = vec![];
    for img in doc.select("img.reader-image")? {
        urls.push(image(SITE, &img.attr("data-src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
