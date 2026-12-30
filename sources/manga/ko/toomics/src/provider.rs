// SPDX-License-Identifier: Apache-2.0
use crate::{SITE, reader::*};
use omnira_source_sdk::{
    host::utilities::join, simple::encode_query_component as encode, templates::catalog::Select,
};

const COMPLETED: &str = "finish/ord/latest";
const LIST: Select<'static> = Select {
    id: "list",
    label: "목록",
    options: &[
        ("인기", "top100/type/famous"),
        ("신작 인기", "top100/type/newest"),
        ("주간 인기", "top100/type/weekly"),
        ("월간 인기", "top100/type/monthly"),
        ("신작", "toon_list/display/G2"),
        ("월요일", "weekly/dow/1"),
        ("화요일", "weekly/dow/2"),
        ("수요일", "weekly/dow/3"),
        ("목요일", "weekly/dow/4"),
        ("금요일", "weekly/dow/5"),
        ("토요일", "weekly/dow/6"),
        ("일요일", "weekly/dow/7"),
        ("완결", COMPLETED),
        ("완결 (2코인)", "finish/ord/2"),
        ("기다리면 무료", "waitfree"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", ""),
        ("학원/액션", "8"),
        ("판타지", "1066"),
        ("드라마", "5"),
        ("로맨스", "1065"),
        ("개그", "2570"),
        ("스포츠", "1444"),
        ("무협/시대극", "1443"),
        ("공포/스릴러", "1441"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![LIST.definition(), GENRE.definition()]
}

// The series page uses /episode/ in its URL. Keep it distinct from
// the ABI's chapter separator by using the public bridge as the work key.
const PREFIX: &str = "webtoon/bridge/toon/";
fn series_id(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix(PREFIX).ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    series_id(path).map(drop)
}
fn linked(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    let route = path.strip_prefix("webtoon/").ok_or(DENIED)?;
    if !["bridge/", "episode/", "detail/code/"]
        .iter()
        .any(|v| route.starts_with(v))
        || route.matches("/toon/").count() != 1
    {
        return Err(DENIED.into());
    }
    let id = route
        .split_once("/toon/")
        .ok_or(DENIED)?
        .1
        .split('/')
        .next()
        .ok_or(DENIED)?;
    Ok(format!("{PREFIX}{}", decimal(id)?))
}

fn artwork(doc: &Node, base: &str, selector: &str, key: &str) -> ResultOf<Option<String>> {
    let src = attr(doc, selector, key)?
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| join(base, s.trim()).ok());
    Ok(cover(src.as_deref()))
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let search = !q.trim().is_empty();
    if search && n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if q.starts_with(&format!("{SITE}/")) {
        return Ok(one_book(details(&linked(q)?)?));
    }
    let (url, doc, selector, title, key) = if search {
        let url = format!(
            "{SITE}/webtoon/search?search_val={}&from=search",
            encode(q.trim())
        );
        let doc = document(&url)?;
        (url, doc, ".srchs__li", ".srch__title-text", "src")
    } else {
        let path = if mode == "latest" {
            "weekly".into()
        } else {
            let list = LIST.selected(f)?.unwrap_or("top100/type/famous");
            match GENRE.selected(f)?.unwrap_or("") {
                "" => list.to_owned(),
                genre if list == COMPLETED => format!("{list}/genre/{genre}"),
                genre => format!("top100/genre/{genre}"),
            }
        };
        let url = format!("{SITE}/webtoon/{path}");
        let doc = form_document(&url, &format!("page={n}&load_contents=Y"))?;
        (url, doc, ".grid__li", ".toon__title", "data-original")
    };
    let rows = doc.select(selector)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for row in &rows {
        let Some(href) = attr(row, "a[href]", "href")? else {
            continue;
        };
        let Ok(path) = linked(&href) else {
            continue;
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let src = artwork(row, &url, "img", key)?;
        books.push(book(
            &path,
            &field(row, title)?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: !search && rows.len() == 24,
    })
}

fn series(path: &str) -> ResultOf<(String, Node, String)> {
    let url = format!("{SITE}/webtoon/episode/toon/{}/ord/desc", series_id(path)?);
    let doc = document(&url)?;
    let title = field(&doc, ".episode__title")?.ok_or(DENIED)?;
    if attr(&doc, "meta[property='product:category3']", "content")?.as_deref() == Some("성인") {
        return Err(DENIED.into());
    }
    Ok((url, doc, title))
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (url, doc, title) = series(path)?;
    let mut status = None;
    let mut genres = vec![];
    for tag in doc.select(".episode__tags .tag")? {
        let text = tag.text();
        let tag = text.trim().trim_start_matches('#');
        match tag {
            "완결" => status = Some("Completed".into()),
            "휴재" => status = Some("On hiatus".into()),
            s if s.ends_with("연재") => {
                status.get_or_insert("Ongoing".into());
            }
            "" => (),
            _ => genres.push(tag.to_owned()),
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        cover_url: artwork(&doc, &url, ".episode__thumbnail", "src")?,
        author: field(&doc, ".episode__author")?
            .map(|s| s.split('/').map(str::trim).collect::<Vec<_>>().join(", ")),
        genres,
        status,
        description: field(&doc, ".episode__summary-article-content")?,
    })
}

// Accept only a literal same-series free viewer route. Never execute
// scripts, follow a redirect, or consult an ownership or purchase endpoint.
fn viewer<'a>(value: &'a str, parent: &str) -> Option<(&'a str, &'a str)> {
    let path = value
        .trim()
        .strip_prefix(SITE)
        .unwrap_or(value.trim())
        .trim_end_matches('/');
    let (code, tail) = path
        .strip_prefix("/webtoon/detail/code/")?
        .split_once("/ep/")?;
    let (number, id) = tail.split_once("/toon/")?;
    if parent != id {
        return None;
    }
    decimal(code).ok()?;
    if let Some((whole, frac)) = number.split_once('.') {
        decimal(whole).ok()?;
        decimal(frac).ok()?;
    } else {
        decimal(number).ok()?;
    }
    Some((code, path))
}
fn free_viewer(link: &Node, parent: &str) -> Option<(String, String)> {
    let href = link.attr("href").unwrap_or_default();
    let action = link.attr("onclick").unwrap_or_default();
    let mut routes = std::iter::once(href.as_str())
        .chain(action.split(['\'', '"']).skip(1).step_by(2))
        .filter_map(|s| viewer(s, parent));
    let (code, path) = routes.next()?;
    if routes.any(|(_, other)| other != path) {
        return None;
    }
    Some((code.into(), path.into()))
}
fn published(raw: &str) -> Option<String> {
    let mut fields = raw.split('.');
    let y = fields.next()?;
    let m = fields.next()?;
    let d = fields.next()?;
    if y.len() != 4 || m.len() != 2 || d.len() != 2 || fields.next().is_some() {
        return None;
    }
    Some(format!("{y}-{m}-{d}T00:00:00+09:00"))
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let parent = series_id(path)?;
        let (_, doc, title) = series(path)?;
        publication = Publication::titled(&title);
        let mut routes = serde_json::Map::new();
        let mut dates = vec![];
        for row in doc.select(".eps__li")? {
            if row.select_first(".sp-icon__play")?.is_some()
                || row.select_first(".episode_coin .ep__bill--free")?.is_none()
            {
                continue;
            }
            let Some(link) = row.select_first("a")? else {
                continue;
            };
            let Some((code, route)) = free_viewer(&link, parent) else {
                continue;
            };
            if routes.insert(code.clone(), Value::String(route)).is_some() {
                return Err(BAD.into());
            }
            let label = field(&row, ".ep__num")?.ok_or(BAD)?;
            let subtitle = field(&row, ".ep__title-two")?.unwrap_or_default();
            let subtitle = subtitle
                .strip_prefix(&format!("{title} "))
                .unwrap_or(&subtitle);
            let subtitle = subtitle
                .strip_suffix(&format!(" {title}"))
                .unwrap_or(subtitle);
            let name = if subtitle.is_empty() || subtitle == title || subtitle == label {
                label.clone()
            } else {
                format!("{label} - {subtitle}")
            };
            let number = label
                .strip_prefix("제 ")
                .and_then(|s| s.strip_suffix('화'))
                .and_then(|s| s.parse().ok());
            chapters.push(chapter(path, &code, &name, number)?);
            dates.push(
                field(&row, ".ep__date")?
                    .as_deref()
                    .and_then(published)
                    .unwrap_or_default(),
            );
        }
        upload_dates(&mut chapters, &dates);
        publication.current_index = Some(Value::Object(routes));
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}
pub fn images(selected: &Selection<'_>, code: &str) -> ResultOf<Images> {
    let path = selected.index()?[code].as_str().ok_or(DENIED)?;
    let url = format!("{SITE}{path}");
    let doc = document(&url)?;
    let mut urls = vec![];
    for img in doc.select(".viewer__img img[src*='/upload/contents/']")? {
        let page = join(&url, img.attr("src").ok_or(BAD)?.trim())?;
        if !page
            .split('?')
            .next()
            .is_some_and(|v| v.contains("/upload/contents/"))
        {
            return Err(DENIED.into());
        }
        urls.push(page);
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewer_has_exact_parent_and_numeric_route() {
        let path = "/webtoon/detail/code/70/ep/1.5/toon/7";
        assert_eq!(viewer(path, "7"), Some(("70", path)));
        assert!(viewer(path, "8").is_none());
        assert!(viewer(&format!("{path}?next=1"), "7").is_none());
        assert!(viewer("/webtoon/detail/code/70/ep/../toon/7", "7").is_none());
        assert!(viewer(&format!("https://invalid.example{path}"), "7").is_none());
    }
    #[test]
    fn actual_series_url_does_not_collide_with_library_separator() {
        assert_eq!(
            linked("/webtoon/episode/toon/12/ord/desc").as_deref(),
            Ok("webtoon/bridge/toon/12")
        );
        assert!(linked("/webtoon/episode/toon/7/toon/8").is_err());
    }
}
