use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("最新", ""),
        ("熱門：本日", "popular-today"),
        ("熱門：本週", "popular-week"),
        ("熱門：所有", "popular"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if local_path(path)? != path
        || !path.starts_with("comics/")
        || path.starts_with("comics/search")
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn cards(doc: &Node, label: &str) -> ResultOf<Vec<Node>> {
    let mut items = vec![];
    for group in doc.select("*:has(> h3 ~ div.comic-rows-videos-div)")? {
        let mut matched = false;
        for el in group.select(":scope > h3, :scope > div.comic-rows-videos-div")? {
            if el.outer_html().starts_with("<h3") {
                matched |= el.text().contains(label);
            } else if matched {
                items.push(el);
            }
        }
    }
    Ok(items)
}

fn source(raw: &str) -> Option<&str> {
    raw.split(',').next()?.split_whitespace().next()
}

fn link(el: &Node) -> ResultOf<(String, String)> {
    let path = href(&el.select_first("a")?.ok_or(BAD)?)?;
    validate(&path)?;
    Ok((path, field(el, "div.comic-rows-videos-title")?.ok_or(BAD)?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let route = match mode {
        "popular" => "comics".to_string(),
        "latest" => format!("comics?page={n}"),
        _ => {
            let mut path = format!("comics/search?query={}&page={n}", encode(q));
            if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
                path.push_str(&format!("&sort={sort}"));
            }
            path
        }
    };
    let doc = document(&format!("{SITE}/{route}"))?;
    let items = match mode {
        "popular" => cards(&doc, "發燒漫畫")?,
        "latest" => cards(&doc, "最新上傳")?,
        _ => doc.select("div#comics-search-tag-top-row + div div.comic-rows-videos-div")?,
    };
    let mut books = vec![];
    for el in items {
        let (path, title) = link(&el)?;
        let raw = attr(&el, "img", "data-srcset")?;
        books.push(book(&path, &title, raw.as_deref().and_then(source))?);
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular"
            && doc.select_first("ul.pagination a[rel='next']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut group = None;
    let mut genres = vec![];
    for row in doc.select("*:has(> div.no-select)")? {
        let values = row
            .select("div.no-select")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>();
        let text = row.text();
        if text.contains("作者：") {
            author = Some(values.join("、"));
        } else if text.contains("社團：") {
            group = Some(values.join("、"));
        } else if text.contains("分類：") {
            genres.extend(values);
        }
    }
    let src = attr(&doc, "div.col-md-4 img", "data-srcset")?;
    Ok(BookDetails {
        key,
        title: field(&doc, "h3.title.comics-metadata-top-row")?.ok_or(BAD)?,
        cover_url: cover(src.as_deref().and_then(source)),
        author: author.or(group),
        description: None,
        status: None,
        genres,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for row in cards(&doc, "相關集數列表")? {
        let (route, title) = link(&row)?;
        let label = if route == path { "當前" } else { "關聯" };
        chapters.push(chapter(
            path,
            &format!("{route}/1"),
            &format!("{label}：{title}"),
            None,
        )?);
    }
    if chapters.is_empty()
        && doc
            .select_first("h3.title.comics-metadata-top-row")?
            .is_some()
    {
        chapters.push(chapter(path, &format!("{path}/1"), "單章節", None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let base = id.strip_suffix("/1").ok_or(DENIED)?;
    validate(base)?;
    let doc = document(&format!("{SITE}/{id}"))?;
    let img = doc.select_first("img#current-page-image")?.ok_or(BAD)?;
    let ext = img.attr("data-extension").ok_or(BAD)?;
    let prefix = img.attr("data-prefix").ok_or(BAD)?;
    let count = attr(&doc, ".comic-show-content-nav", "data-pages")?
        .ok_or(BAD)?
        .parse::<usize>()
        .map_err(|_| BAD)?;
    if !(1..=1024).contains(&count) {
        return Err(LIMIT.into());
    }
    let detail = document(&format!("{SITE}/{base}"))?;
    let mut formats = std::collections::BTreeMap::new();
    for a in detail.select("a[href]:has(img[data-srcset])")? {
        let Ok(path) = href(&a) else { continue };
        let Some((parent, index)) = path.rsplit_once('/') else {
            continue;
        };
        if parent != base {
            continue;
        }
        let Some(raw) = attr(&a, "img", "data-srcset")? else {
            continue;
        };
        if let Some((_, suffix)) = source(&raw).and_then(|s| s.rsplit_once('.'))
            && let Ok(n) = index.parse::<usize>()
        {
            formats.insert(n, suffix.to_string());
        }
    }
    let mut urls = vec![];
    for n in 1..=count {
        let suffix = formats.get(&n).unwrap_or(&ext);
        if !matches!(suffix.as_str(), "jpg" | "jpeg" | "webp" | "png") {
            return Err(BAD.into());
        }
        urls.push(image(SITE, &format!("{prefix}{n}.{suffix}"))?);
    }
    Ok(Images::Direct(urls))
}
