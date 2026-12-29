//! The registration is Simplified Chinese. Keep the upstream title_no in
//! the canonical list URL, and follow only the linked continuation.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const DAY: Select<'static> = Select {
    id: "weekday",
    label: "更新日",
    options: &[
        ("全部", ""),
        ("周一", "MONDAY"),
        ("周二", "TUESDAY"),
        ("周三", "WEDNESDAY"),
        ("周四", "THURSDAY"),
        ("周五", "FRIDAY"),
        ("周六", "SATURDAY"),
        ("周日", "SUNDAY"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![DAY.definition()]
}

fn number(url: &str) -> ResultOf<&str> {
    let args = url.split_once('?').ok_or(DENIED)?.1;
    let mut ids = args.split('&').filter_map(|s| s.strip_prefix("title_no="));
    let value = decimal(ids.next().ok_or(DENIED)?)?;
    if ids.next().is_some() {
        return Err(DENIED.into());
    }
    Ok(value)
}

fn list(raw: &str) -> ResultOf<String> {
    let path = raw.split_once('?').ok_or(DENIED)?.0;
    let pieces = path.split('/').collect::<Vec<_>>();
    if !matches!(pieces.as_slice(), [_, _, "list"])
        || pieces
            .iter()
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_alphanumeric() || "-_%".contains(c)))
        || path.to_lowercase().contains("%2e")
    {
        return Err(DENIED.into());
    }
    Ok(format!("{path}?title_no={}", number(raw)?))
}

pub fn validate(path: &str) -> ResultOf<()> {
    if list(path)? == path {
        Ok(())
    } else {
        Err(DENIED.into())
    }
}

fn href(el: &Node) -> ResultOf<String> {
    let raw = el.attr("href").ok_or(BAD)?;
    let url = image(SITE, &raw)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        if n == 1 {
            let row = details(&list(raw)?)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let (url, selector) = if mode == "search" && !q.is_empty() {
        let mut url = format!("{SITE}/search?keyword={}", encode_query_component(q));
        if n > 1 {
            url.push_str(&format!("&page={n}"));
        }
        (
            url,
            "#content > div.card_wrap.search ul:not(#filterLayer) li a".to_string(),
        )
    } else if n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    } else {
        let day = DAY.selected(filters)?.unwrap_or_default();
        let suffix = if mode == "latest" {
            "?sortOrder=UPDATE&webtoonCompleteType=ONGOING"
        } else {
            ""
        };
        let selector = if !day.is_empty() {
            format!("div#dailyList > div._list_{day} li > a")
        } else if mode == "latest" {
            "div#dailyList .daily_section li a".into()
        } else {
            "div#dailyList .daily_section li a, div.daily_lst.comp li a".into()
        };
        (format!("{SITE}/dailySchedule{suffix}"), selector)
    };
    let doc = document(&url)?;
    for a in doc.select(&selector)? {
        let path = list(&href(&a)?)?;
        if seen.insert(path.clone()) {
            let title = a.select_first("p.subj")?.ok_or(BAD)?.text();
            let src = a.select_first("img")?.and_then(|el| el.attr("src"));
            books.push(book(&path, &title, src.as_deref())?);
        }
    }
    let has_next_page = !q.is_empty()
        && doc
            .select_first("div.more_area, div.paginate a[onclick] + a")?
            .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let day = doc
        .select_first("#_asideDetail p.day_info")?
        .map(|el| el.text())
        .unwrap_or_default();
    let status = if day.contains("更新") {
        Some("Ongoing".into())
    } else if day.contains("完结") {
        Some("Completed".into())
    } else {
        None
    };
    let style = doc
        .select_first("#content > div.cont_box > div.detail_body")?
        .and_then(|node| node.attr("style"));
    let bg = style
        .as_deref()
        .and_then(|s| s.split_once("url("))
        .and_then(|(_, s)| s.split_once(')'))
        .map(|(url, _)| url.trim().trim_matches(['"', '\'']));
    let src = doc.select_first("#content > div.cont_box > div.detail_header > span.thmb img:not([alt='Representative image'])")?
        .and_then(|el| el.attr("src"));
    let mut genres = vec![];
    for tag in doc.select(".detail_header .info .genre")? {
        genres.extend(tag.text().split_whitespace().map(str::to_owned));
    }
    Ok(BookDetails {
        key,
        title: doc.select_first("h1.subj, h3.subj")?.ok_or(BAD)?.text(),
        author: doc
            .select_first(".detail_header .info .author, .detail_header .info .author_area")?
            .map(|el| el.text()),
        description: doc
            .select_first("#_asideDetail p.summary")?
            .map(|el| el.text()),
        genres,
        status,
        cover_url: cover(bg.or(src.as_deref())),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 4 {
        return Err(LIMIT.into());
    }
    let mut route = path.to_string();
    let mut chapters = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=n {
        if !seen.insert(route.clone()) || list(&route)? != path {
            return Err(DENIED.into());
        }
        let doc = document(&format!("{SITE}/{route}"))?;
        let next = doc.select_first("div.paginate a[onclick] + a")?;
        if page == n {
            for row in doc.select("ul#_listUl li")? {
                let url = href(&row.select_first("a")?.ok_or(BAD)?)?;
                if number(&url)? != number(path)? {
                    return Err(DENIED.into());
                }
                let name = row.select_first("span.subj span")?.ok_or(BAD)?.text();
                chapters.push(chapter(path, &url, &name, None)?);
            }
            return Ok(ChapterPage {
                chapters,
                has_next_page: next.is_some(),
            });
        }
        let Some(a) = next else { break };
        route = href(&a)?;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    if number(path)? != number(id)? {
        return Err(DENIED.into());
    }
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("div#_imageList > img")? {
        urls.push(image(SITE, &img.attr("data-url").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
