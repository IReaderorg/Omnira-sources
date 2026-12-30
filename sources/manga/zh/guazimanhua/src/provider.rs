use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CID: Select<'static> = Select {
    id: "cid",
    label: "分类",
    options: &[
        ("全部", "0"),
        ("耽美", "41"),
        ("恋爱", "9"),
        ("校园", "29"),
        ("霸总", "5"),
        ("都市", "42"),
        ("穿越", "8"),
        ("古风", "23"),
        ("玄幻", "25"),
        ("奇幻", "31"),
        ("科幻", "22"),
        ("灵异", "21"),
        ("动作", "54"),
        ("悬疑", "11"),
        ("冒险", "30"),
        ("搞笑", "15"),
        ("热血", "13"),
        ("恐怖", "14"),
        ("系统", "148"),
        ("逆袭", "97"),
        ("脑洞", "55"),
        ("复仇", "61"),
        ("真人", "17"),
        ("其它", "27"),
    ],
};
const CITY: Select<'static> = Select {
    id: "city",
    label: "地区",
    options: &[
        ("全部", "0"),
        ("大陆", "42"),
        ("欧美", "43"),
        ("港台", "77"),
        ("日韩", "78"),
        ("国漫", "338"),
    ],
};
const AUDIENCE: Select<'static> = Select {
    id: "audience",
    label: "受众",
    options: &[("全部", "0"), ("男频", "1"), ("女频", "2")],
};
const IS_END: Select<'static> = Select {
    id: "is_end",
    label: "进度",
    options: &[("全部", "0"), ("连载中", "2"), ("已完结", "1")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("人气", "hits"),
        ("今日热门", "daily"),
        ("更新", "update"),
        ("评分", "score"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        CID.definition(),
        CITY.definition(),
        AUDIENCE.definition(),
        IS_END.definition(),
        SORT.definition(),
    ]
}

fn route(raw: &str, prefix: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    let path = url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    let args = path.strip_prefix(prefix).ok_or(DENIED)?;
    if args.is_empty()
        || args.len() > 256
        || !args.split('&').all(|arg| {
            arg.split_once('=').is_some_and(|(k, v)| {
                !k.is_empty()
                    && !v.is_empty()
                    && k.bytes()
                        .chain(v.bytes())
                        .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
            })
        })
    {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

fn validate_route(path: &str) -> ResultOf<()> {
    if route(path, "comic.php?")? == path {
        return Ok(());
    }
    Err(DENIED.into())
}

fn browse(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/comic.php?")) {
        return Ok(one_book(work_details(&route(q, "comic.php?")?)?));
    }
    let mut parts = vec![];
    let mut sort = if mode == "latest" { "update" } else { "hits" };
    if mode == "search" {
        if !q.is_empty() {
            parts.push(format!("keyword={}", encode(q)));
        }
        for item in [CID, CITY, AUDIENCE, IS_END] {
            if let Some(value) = item.selected(filters)?.filter(|s| *s != "0") {
                parts.push(format!("{}={value}", item.id));
            }
        }
        sort = SORT.selected(filters)?.unwrap_or("hits");
    }
    parts.push(format!("sort={sort}&page={n}"));
    let doc = document(&format!("{SITE}/category.php?{}", parts.join("&")))?;
    let mut books = vec![];
    for card in doc.select("article.card")? {
        let path = route(
            &attr(&card, "a.cover-wrap", "href")?.ok_or(BAD)?,
            "comic.php?",
        )?;
        let title = field(&card, "h3 a")?.ok_or(BAD)?;
        let mut row = book(&path, &title, attr(&card, "img.cover", "src")?.as_deref())?;
        row.author =
            field(&card, "div.meta")?.map(|s| s.split(" · ").next().unwrap_or_default().to_owned());
        books.push(row);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select("nav.pager a")?.iter().any(|a| a.text() == ">"),
    })
}

fn work_details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select("div.cinema-strip > div")? {
        if field(&row, "span")?.as_deref() == Some("作者") {
            author = field(&row, "b")?;
            break;
        }
    }
    let tags = field(&doc, "p.mobile-comic-tags")?.unwrap_or_default();
    let meta = field(&doc, "p.mobile-comic-meta")?.unwrap_or_default();
    Ok(BookDetails {
        key,
        title: field(&doc, "div.mobile-comic-title")?.ok_or(BAD)?,
        author,
        cover_url: cover(attr(&doc, "img.mobile-comic-cover", "src")?.as_deref()),
        description: field(&doc, "p.mobile-comic-desc")?,
        genres: tags
            .split('/')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        status: ["完结", "连载"]
            .iter()
            .find(|s| meta.contains(**s))
            .map(|s| s.to_string()),
    })
}

fn chapter_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select("section.mobile-comic-all-chapters div.mobile-chapter-grid a")? {
            let id = route(&a.attr("href").ok_or(BAD)?, "chapter.php?")?;
            chapters.push(chapter(path, &id, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

fn viewer(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("section[data-reader-images] img")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}

// Keep public query URLs for existing ABI 1 entries. New illustrated work
// keys are relative, and only this call's fresh index supplies viewer URLs.
const WORK: &str = "series/";
#[derive(Default)]
pub struct Series;
impl Profile for Series {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}
// Guazi links can carry more than one field. The validated grammar
// excludes slashes so field/value pairs are unambiguous path segments.
fn fields(raw: &str, prefix: &str) -> ResultOf<String> {
    let path = route(raw, prefix)?;
    let query = path.strip_prefix(prefix).ok_or(DENIED)?;
    let mut seen = std::collections::BTreeSet::new();
    for pair in query.split('&') {
        let (key, _) = pair.split_once('=').ok_or(DENIED)?;
        if !seen.insert(key) {
            return Err(DENIED.into());
        }
    }
    Ok(query.replace(['=', '&'], "/"))
}
fn projected(route: &str) -> ResultOf<String> {
    Ok(format!("{WORK}{}", fields(route, "comic.php?")?))
}
fn public(key: &str) -> ResultOf<String> {
    if let Some(segments) = key.strip_prefix(WORK) {
        let mut parts = segments.split('/');
        let mut params = vec![];
        while let Some(name) = parts.next() {
            let value = parts.next().ok_or(DENIED)?;
            params.push(format!("{name}={value}"));
        }
        let url = format!("comic.php?{}", params.join("&"));
        if projected(&url)? != key {
            return Err(DENIED.into());
        }
        return Ok(url);
    }
    validate_route(key)?;
    Ok(key.into())
}
fn episode(route: &str) -> ResultOf<String> {
    fields(route, "chapter.php?")
}

pub fn validate(key: &str) -> ResultOf<()> {
    public(key).map(drop)
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = browse(mode, q, n, filters)?;
    let prefix = format!("{SITE}/");
    for item in &mut page.books {
        item.key = projected(item.key.strip_prefix(&prefix).ok_or(DENIED)?)?;
    }
    Ok(page)
}
pub fn details(key: &str) -> ResultOf<BookDetails> {
    let mut details = work_details(&public(key)?)?;
    if key.starts_with(WORK) {
        details.key = key.to_owned();
    }
    Ok(details)
}
pub fn chapters(key: &str, n: u32) -> ResultOf<Index> {
    let path = public(key)?;
    let mut index = Index::from(chapter_page(&path, n)?);
    if key.starts_with(WORK) {
        let prefix = format!("{SITE}/{path}/episode/");
        let mut routes = serde_json::Map::new();
        for row in &mut index.page.chapters {
            let route = row.key.strip_prefix(&prefix).ok_or(DENIED)?;
            let id = episode(route)?;
            let entry = format!("{SITE}/{key}/episode/{id}");
            if routes.insert(id, Value::String(route.to_owned())).is_some() {
                return Err(BAD.into());
            }
            row.key = entry;
        }
        index.publication.current_index = Some(Value::Object(routes));
    }
    Ok(index)
}
pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let route = if selected.starts_with(WORK) {
        selected.index()?[id].as_str().ok_or(DENIED)?
    } else {
        id
    };
    viewer(&public(selected)?, route)
}
