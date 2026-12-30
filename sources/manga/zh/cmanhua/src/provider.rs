//! Keiyoushi CManhua.kt (legacy en.cmanhua, versionId 2).
//! Follow only the advertised browse pager and chapter-range controls.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Order by",
    options: &[
        ("Update time", "updated_desc"),
        ("Views", "views_desc"),
        ("Bookmarks", "bookmark_desc"),
        ("Number of chapters", "chapter_desc"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), STATUS.definition()]
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

fn control(a: &Node, group: &str, action: &str) -> ResultOf<String> {
    let href = a.attr("href").ok_or(DENIED)?;
    let target = href
        .strip_prefix("javascript:__doPostBack('")
        .and_then(|s| s.split_once('\''))
        .filter(|(_, end)| matches!(end.trim_end_matches(';'), ",'')" | ", '')"))
        .map(|(name, _)| name)
        .ok_or(DENIED)?;
    let parts = target.split('$').collect::<Vec<_>>();
    if !(4..=7).contains(&parts.len())
        || !target
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c))
        || parts[parts.len() - 3] != group
        || parts.last() != Some(&action)
        || !parts[parts.len() - 2]
            .strip_prefix("ctl")
            .is_some_and(|s| decimal(s).is_ok())
        || !parts.contains(&"MainContent")
    {
        return Err(DENIED.into());
    }
    Ok(target.to_owned())
}

fn next(doc: &Node) -> ResultOf<Option<String>> {
    for a in doc.select("a[id^='MainContent_rptPager_lnkPage']")? {
        if a.text().trim() == ">" {
            return Ok(Some(control(&a, "rptPager", "lnkPage")?));
        }
    }
    Ok(None)
}

fn postback(doc: &Node, route: &str, target: &str) -> ResultOf<Node> {
    let form = doc.select_first("form#ctl01")?.ok_or(DENIED)?;
    let url = format!("{SITE}/{route}");
    let action = form.attr("action").ok_or(DENIED)?;
    if action != url
        && action != format!("/{route}")
        && action != format!("./{route}")
        && action != route
    {
        return Err(DENIED.into());
    }
    if form
        .attr("method")
        .is_some_and(|m| !m.eq_ignore_ascii_case("post"))
    {
        return Err(DENIED.into());
    }
    let mut body = format!("__EVENTTARGET={}", encode(target));
    let mut seen = std::collections::BTreeSet::new();
    for field in form.select("input[type=hidden][name]")? {
        let name = field.attr("name").ok_or(BAD)?;
        if !matches!(
            name.as_str(),
            "__VIEWSTATE"
                | "__VIEWSTATEGENERATOR"
                | "__EVENTARGUMENT"
                | "__EVENTVALIDATION"
                | "__LASTFOCUS"
        ) {
            continue;
        }
        if !seen.insert(name.clone()) {
            return Err(DENIED.into());
        }
        let value = field.attr("value").unwrap_or_default();
        if matches!(name.as_str(), "__EVENTARGUMENT" | "__LASTFOCUS") && !value.is_empty() {
            return Err(DENIED.into());
        }
        if value.len() > 4096 {
            return Err(LIMIT.into());
        }
        body.push_str(&format!("&{name}={}", encode(&value)));
    }
    if !seen.contains("__VIEWSTATE") {
        return Err(DENIED.into());
    }
    if body.len() > 4096 {
        return Err(LIMIT.into());
    }
    form_document(&url, &body)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.contains("://") {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if !q.is_empty() {
        if n == 1 {
            let results = xhr_json(&format!(
                "{SITE}/Modules/Search/SearchHandler.ashx?q={}",
                encode(q)
            ))?;
            for row in array(&results)? {
                let path = format!("comic/{}", required(&row["slug"])?);
                validate(&path)?;
                books.push(book(
                    &path,
                    required(&row["title"])?,
                    row["cover"].as_str(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if n > 8 {
        return Err(LIMIT.into());
    }
    let sort = SORT.selected(filters)?.unwrap_or(if mode == "popular" {
        "views_desc"
    } else {
        "updated_desc"
    });
    let mut route = format!("Browse?orderBy={sort}");
    if let Some(status) = STATUS.selected(filters)?.filter(|v| !v.is_empty()) {
        route.push_str(&format!("&status={status}"))
    }
    let mut doc = document(&format!("{SITE}/{route}"))?;
    for _ in 1..n {
        let Some(target) = next(&doc)? else {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        };
        doc = postback(&doc, &route, &target)?;
    }
    for link in doc.select("#browseSection a[href^='/comic/']")? {
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, ".comic-title")?.ok_or(BAD)?,
            attr(&link, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: next(&doc)?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/{path}"))?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "#MainContent_lblTitle")?.ok_or(BAD)?,
        author: field(&doc, "#MainContent_lblAuthor")?,
        status: field(&doc, "#MainContent_lblStatus")?,
        genres: doc.select(".cd-tag")?.iter().map(Node::text).collect(),
        description: field(&doc, "#MainContent_lblDescription")?,
        cover_url: cover(attr(&doc, "#MainContent_imgCover", "src")?.as_deref()),
    })
}

fn append(
    doc: &Node,
    path: &str,
    seen: &mut std::collections::BTreeSet<String>,
    items: &mut Vec<ChapterItem>,
    dates: &mut Vec<String>,
) -> ResultOf<()> {
    for row in doc.select("li.cd-chapter-item")? {
        let a = row.select_first("a.cd-chapter-link")?.ok_or(BAD)?;
        let href = a.attr("href").ok_or(BAD)?;
        let raw = href.strip_prefix(SITE).unwrap_or(&href);
        let id = decimal(raw.strip_prefix("/ReadComic?id=").ok_or(DENIED)?)?;
        if !seen.insert(id.to_owned()) {
            continue;
        }
        if seen.len() > 4096 {
            return Err(LIMIT.into());
        }
        let mut title = a.text();
        let mut number = None;
        if let Some((head, tail)) = title.split_once(':') {
            let label = head
                .trim_start_matches(|c: char| !c.is_ascii_digit())
                .trim();
            if let Ok(n) = label.parse::<f32>()
                && n.is_finite()
            {
                number = Some(n);
                title = format!("Chapter {label}: {}", tail.trim());
            }
        }
        items.push(chapter(path, id, &title, number)?);
        dates.push(
            field(&row, "span.small")?
                .as_deref()
                .and_then(|date| day_first(&date.replace('/', ".")))
                .unwrap_or_default(),
        );
    }
    Ok(())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let title = field(&doc, "#MainContent_lblTitle")?.ok_or(BAD)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut dates = vec![];
        let targets =
            doc.select("#MainContent_ctl12 a[href*='rptChapterRanges']:not(.btn-primary)")?;
        if targets.len() > 6 {
            return Err(LIMIT.into());
        }
        append(&doc, path, &mut seen, &mut chapters, &mut dates)?;
        for link in targets {
            let target = control(&link, "rptChapterRanges", "lnkRange")?;
            let page = postback(&doc, path, &target)?;
            if field(&page, "#MainContent_lblTitle")?.as_deref() != Some(title.as_str()) {
                return Err(DENIED.into());
            }
            if page.select_first("li.cd-chapter-item")?.is_none() {
                return Err(BAD.into());
            }
            append(&page, path, &mut seen, &mut chapters, &mut dates)?;
        }
        publication.title = Some(title);
        upload_dates(&mut chapters, &dates);
        chapters.reverse();
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/ReadComic?id={}", decimal(id)?))?;
    let mut urls = vec![];
    for img in doc.select("img.chapter-image")? {
        let src = img
            .attr("data-src")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        urls.push(image(SITE, &src)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
