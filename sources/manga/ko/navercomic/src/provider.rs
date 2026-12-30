use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const MOBILE: &str = "https://m.comic.naver.com";
const SECTION: Select<'static> = Select {
    id: "section",
    label: "Naver Comic",
    options: &[
        ("Naver Webtoon", "webtoon"),
        ("Naver Webtoon Best Challenge", "bestChallenge"),
        ("Naver Webtoon Challenge", "challenge"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SECTION.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (kind, title) = path.split_once('/').ok_or(DENIED)?;
    if !SECTION.options.iter().any(|(_, tag)| *tag == kind) {
        return Err(DENIED.into());
    }
    decimal(title)?;
    Ok(())
}

fn row_book(row: &Value, kind: &str) -> ResultOf<BookItem> {
    let id = row["titleId"].as_u64().ok_or(BAD)?;
    let mut item = book(
        &format!("{kind}/{id}"),
        required(&row["titleName"])?,
        row["thumbnailUrl"].as_str(),
    )?;
    if let Some(artists) = row["communityArtists"].as_array() {
        let names = artists
            .iter()
            .filter_map(|v| v["name"].as_str())
            .collect::<Vec<_>>();
        item.author = (!names.is_empty()).then(|| names.join(", "));
    }
    Ok(item)
}

fn weekday(sort: &str, page: u32) -> ResultOf<BookPage> {
    let mut books = vec![];
    if page == 1 {
        let url = format!("{MOBILE}/webtoon/weekday?sort={sort}");
        let doc = document(&url)?;
        let mut seen = std::collections::BTreeSet::new();
        for card in doc.select(".list_toon > .item")? {
            let Some(href) = card.select_first("a")?.and_then(|node| node.attr("href")) else {
                continue;
            };
            let Ok(link) = join(&url, href.trim()) else {
                continue;
            };
            let Some((path, query)) = link.split('#').next().unwrap_or_default().split_once('?')
            else {
                continue;
            };
            if !matches!(
                path.strip_prefix(MOBILE)
                    .or_else(|| path.strip_prefix(SITE))
                    .unwrap_or(path),
                "/webtoon/list"
            ) {
                continue;
            }
            let Some(id) = query.split('&').find_map(|kv| kv.strip_prefix("titleId=")) else {
                continue;
            };
            if !seen.insert(id.to_string()) {
                continue;
            }
            let title = card.select_first("strong")?.ok_or(BAD)?.text();
            let src = card
                .select_first("img")?
                .and_then(|el| el.attr("src"))
                .filter(|v| !v.trim().is_empty())
                .and_then(|v| join(&url, v.trim()).ok());
            let mut item = book(&format!("webtoon/{}", decimal(id)?), &title, src.as_deref())?;
            item.author = card
                .select_first("span.author")?
                .map(|a| a.text().replace(" / ", ", "));
            books.push(item);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{MOBILE}/"))
        .or_else(|| q.strip_prefix(&format!("{SITE}/")))
    {
        let (route, params) = raw.split_once('?').ok_or(DENIED)?;
        let (section, action) = route.split_once('/').ok_or(DENIED)?;
        if !matches!(action, "list" | "detail") {
            return Err(DENIED.into());
        }
        let mut titles = params
            .split('#')
            .next()
            .ok_or(DENIED)?
            .split('&')
            .filter_map(|pair| pair.strip_prefix("titleId="));
        let title = titles.next().ok_or(DENIED)?;
        if titles.next().is_some() {
            return Err(DENIED.into());
        }
        let path = format!("{section}/{}", decimal(title)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let kind = SECTION.selected(filters)?.unwrap_or("webtoon");
    let (route, list) = if mode == "search" {
        (
            format!(
                "search/{kind}?keyword={}&page={n}",
                encode_query_component(q)
            ),
            "searchList",
        )
    } else if kind == "webtoon" {
        return weekday(
            if mode == "latest" {
                "UPDATE"
            } else {
                "ALL_READER"
            },
            n,
        );
    } else {
        let order = if mode == "latest" { "UPDATE" } else { "VIEW" };
        (format!("{kind}/list?order={order}&page={n}"), "list")
    };
    let data = xhr_json(&format!("{SITE}/api/{route}"))?;
    let books = array(&data[list])?
        .iter()
        .map(|r| row_book(r, kind))
        .collect::<ResultOf<Vec<_>>>()?;
    let has_next_page = match data["pageInfo"]["nextPage"].as_u64() {
        Some(0) => false,
        Some(next) if next == u64::from(n) + 1 => true,
        None if list == "list" => !books.is_empty(),
        _ => return Err(BAD.into()),
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (kind, id) = path.split_once('/').ok_or(DENIED)?;
    let row = xhr_json(&format!("{SITE}/api/article/list/info?titleId={id}"))?;
    let item = row_book(&row, kind)?;
    if item.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    let status = if row["rest"] == true {
        "On hiatus"
    } else if row["finished"] == true {
        "Completed"
    } else {
        "Ongoing"
    };
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        description: row["synopsis"].as_str().map(str::to_owned),
        status: Some(status.into()),
        genres: vec![],
    })
}

// serviceDateDescription uses yy.M.d at Seoul midnight. A clock-only
// label cannot identify a day without an authoritative response date.
fn published(label: &str) -> Option<String> {
    let mut parts = label.trim().split('.');
    let year = parts.next()?;
    if year.len() != 2 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let month = parts.next()?.parse::<u8>().ok()?;
    let day = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(format!("20{year}-{month:02}-{day:02}T00:00:00+09:00"))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let (_, id) = path.split_once('/').ok_or(DENIED)?;
    let data = xhr_json(&format!("{SITE}/api/article/list?titleId={id}&page={n}"))?;
    if data["titleId"].as_u64().ok_or(BAD)?.to_string() != id {
        return Err(DENIED.into());
    }
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["articleList"])? {
        dates.push(
            row["serviceDateDescription"]
                .as_str()
                .and_then(published)
                .unwrap_or_default(),
        );
        let no = row["no"].as_u64().ok_or(BAD)?;
        chapters.push(chapter(
            path,
            &no.to_string(),
            required(&row["subtitle"])?,
            Some(no as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    let next = data["pageInfo"]["nextPage"].as_u64().ok_or(BAD)?;
    if next != 0 && next != u64::from(n) + 1 {
        return Err(BAD.into());
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: next != 0,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (kind, title) = path.split_once('/').ok_or(DENIED)?;
    let url = format!("{SITE}/{kind}/detail?titleId={title}&no={}", decimal(id)?);
    let doc = document(&url)?;
    let mut nodes = doc.select(".wt_viewer img")?;
    let mobile = nodes.is_empty();
    if mobile {
        nodes = doc.select(".toon_view_lst img.toon_image")?;
    }
    let mut urls = vec![];
    for node in nodes {
        let lazy = mobile
            .then(|| node.attr("data-src"))
            .flatten()
            .filter(|s| !s.trim().is_empty());
        let src = lazy
            .or_else(|| node.attr("src"))
            .filter(|s| !s.trim().is_empty())
            .ok_or(BAD)?;
        urls.push(join(&url, src.trim())?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
