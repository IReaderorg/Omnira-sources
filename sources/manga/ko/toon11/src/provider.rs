use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("인기만화", "/bbs/board.php?bo_table=toon_c"),
        (
            "최신만화",
            "/bbs/board.php?bo_table=toon_c&tablename=최신만화&type=upd",
        ),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[("전체", "0"), ("완결", "1")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("전체", ""),
        ("SF", "SF"),
        ("무협", "무협"),
        ("TS", "TS"),
        ("개그", "개그"),
        ("드라마", "드라마"),
        ("러브코미디", "러브코미디"),
        ("먹방", "먹방"),
        ("백합", "백합"),
        ("붕탁", "붕탁"),
        ("스릴러", "스릴러"),
        ("스포츠", "스포츠"),
        ("시대", "시대"),
        ("액션", "액션"),
        ("순정", "순정"),
        ("일상+치유", "일상%2B치유"),
        ("추리", "추리"),
        ("판타지", "판타지"),
        ("학원", "학원"),
        ("호러", "호러"),
        ("BL", "BL"),
        ("17", "17"),
        ("이세계", "이세계"),
        ("전생", "전생"),
        ("라노벨", "라노벨"),
        ("애니화", "애니화"),
        ("TL", "TL"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), STATUS.definition(), GENRE.definition()]
}

const SERIES: &str = "bbs/board.php?bo_table=toons&is=";

fn validate_route(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix(SERIES).ok_or(DENIED)?).map(|_| ())
}

fn param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    let mut values = query
        .split('&')
        .filter_map(|arg| arg.split_once('='))
        .filter_map(|(k, v)| (k == key).then_some(v));
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn browse(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(args) = q
        .strip_prefix(&format!("{SITE}/bbs/board.php?"))
        .or_else(|| q.strip_prefix("https://11toon.com/bbs/board.php?"))
    {
        if param(args, "bo_table") != Some("toons") {
            return Err(DENIED.into());
        }
        let path = format!("{SERIES}{}", decimal(param(args, "is").ok_or(BAD)?)?);
        return Ok(one_book(work_details(&path)?));
    }
    let url = if mode == "popular" && n == 1 {
        format!("{SITE}/bbs/board.php?bo_table=toon_c&is_over=0")
    } else if mode == "latest" {
        format!("{SITE}/bbs/board.php?bo_table=toon_c&sord=&type=upd&page={n}")
    } else if !q.is_empty() {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        format!("{SITE}/bbs/search_stx.php?stx={}", encode(q))
    } else {
        let route = SORT
            .selected(filters)?
            .unwrap_or(SORT.options[0].1)
            .replace("최신만화", &encode("최신만화"));
        let status = STATUS.selected(filters)?.unwrap_or("0");
        let mut url = format!("{SITE}{route}&is_over={status}");
        if n > 1 {
            url.push_str(&format!("&page={n}"));
        }
        if let Some(value) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&sca={}", encode(value)));
        }
        url
    };
    let doc = document(&url)?;
    for item in doc.select("li[data-id]")? {
        let id = item.attr("data-id").ok_or(BAD)?;
        let path = format!("{SERIES}{}", decimal(&id)?);
        let src = if mode == "popular" {
            attr(&item, ".homelist-thumb", "data-mobile-image")?
        } else {
            let style = attr(&item, ".homelist-thumb", "style")?.unwrap_or_default();
            style
                .split_once("url('")
                .and_then(|(_, rhs)| rhs.split_once("')"))
                .map(|(s, _)| s.to_string())
        };
        books.push(book(
            &path,
            &field(&item, ".homelist-title")?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: q.is_empty() && doc.select_first(".pg_end")?.is_some(),
    })
}

fn work_details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let spans = doc.select("span")?;
    let value = |label: &str| {
        spans
            .windows(2)
            .find(|pair| pair[0].text().contains(label))
            .map(|pair| pair[1].text())
    };
    let genres = value("장르")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    Ok(BookDetails {
        key,
        title: field(&doc, "h2.title")?.ok_or(BAD)?,
        author: value("작가"),
        description: value("소개"),
        genres,
        status: value("분류"),
        cover_url: cover(attr(&doc, "img.banner", "src")?.as_deref()),
    })
}

fn board(raw: &str) -> ResultOf<String> {
    let link = raw
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| raw.strip_prefix('/'));
    let path = match link {
        Some(route) => route.to_string(),
        None => format!("bbs/{}", raw.trim_start_matches("./")),
    };
    if !path.starts_with("bbs/board.php?") || path.len() > 500 || path.contains(['#', '\\', ' ']) {
        return Err(DENIED.into());
    }
    Ok(path)
}

fn chapter_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let mut route = path.to_string();
        let mut seen = std::collections::BTreeSet::new();
        loop {
            if seen.len() >= 8 || !seen.insert(route.clone()) {
                return Err(LIMIT.into());
            }
            let doc = document(&format!("{SITE}/{route}"))?;
            for item in doc.select("#comic-episode-list > li")? {
                let Some(button) = item.select_first("button")? else {
                    continue;
                };
                let onclick = button.attr("onclick").unwrap_or_default();
                let Some((_, rhs)) = onclick.split_once("location.href='.") else {
                    continue;
                };
                let (raw, _) = rhs.split_once('\'').ok_or(BAD)?;
                let id = board(&format!(".{raw}"))?;
                let args = id.split_once('?').ok_or(DENIED)?.1;
                if args.split('&').any(|p| p.starts_with("is="))
                    && param(args, "is") != path.strip_prefix(SERIES)
                {
                    return Err(DENIED.into());
                }
                chapters.push(chapter(
                    path,
                    &id,
                    &field(&button, ".episode-title")?.ok_or(BAD)?,
                    None,
                )?);
            }
            let Some(next) = attr(&doc, ".pg_current ~ .pg_page", "href")? else {
                break;
            };
            route = board(&next)?;
            let args = route.split_once('?').ok_or(BAD)?.1;
            if param(args, "is") != path.strip_prefix(SERIES) {
                return Err(DENIED.into());
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

fn viewer(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    for script in doc.select("script")? {
        let text = script.outer_html();
        for rest in text.split("img_list").skip(1) {
            let Some(rhs) = rest.trim_start().strip_prefix('=') else {
                continue;
            };
            let mut stream = serde_json::Deserializer::from_str(rhs).into_iter::<Vec<String>>();
            let pages = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
            let urls = pages
                .iter()
                .map(|s| image(SITE, s))
                .collect::<ResultOf<Vec<_>>>()?;
            return Ok(Images::Direct(urls));
        }
    }
    Err("source.removed".into())
}

// Keep public query URLs for existing ABI 1 entries. New illustrated work
// keys are relative, and only this call's fresh index supplies viewer URLs.
const WORK: &str = "series/";
#[derive(Default)]
pub struct Series;
impl Profile for Series {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}
fn projected(route: &str) -> ResultOf<String> {
    let id = decimal(route.strip_prefix(SERIES).ok_or(DENIED)?)?;
    Ok(format!("{WORK}{id}"))
}
fn public(key: &str) -> ResultOf<String> {
    if let Some(id) = key.strip_prefix(WORK) {
        return Ok(format!("{SERIES}{}", decimal(id)?));
    }
    validate_route(key)?;
    Ok(key.into())
}
fn episode(route: &str) -> ResultOf<String> {
    let query = route.strip_prefix("bbs/board.php?").ok_or(DENIED)?;
    Ok(decimal(param(query, "wr_id").ok_or(DENIED)?)?.into())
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
