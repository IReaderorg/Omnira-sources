//! Public Vietnamese listings and plain page routes from Keiyoushi Koi.kt.
//! Password, sign-in and protected image responses stop the entire chapter.
use crate::{PROFILE, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;
use std::collections::BTreeSet;

fn med() -> bool {
    PROFILE == "medamtruyen"
}

fn prefix() -> &'static str {
    if med() || PROFILE == "panomic" {
        "truyen/"
    } else {
        "truyen-tranh/"
    }
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, prefix())?;
    if path.ends_with('/')
        || path.len() > 160
        || (PROFILE == "panomic" && path.starts_with("truyen/novel-"))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn picture(node: &Node) -> Option<String> {
    ["data-lazy-src", "data-src", "src"].iter().find_map(|k| {
        node.attr(k)
            .filter(|s| !s.is_empty() && !s.starts_with("data:"))
    })
}

fn work_link(raw: &str) -> ResultOf<Option<String>> {
    let path = local_path(raw)?.trim_end_matches('/').to_owned();
    if !path.starts_with(prefix()) || (PROFILE == "panomic" && path.starts_with("truyen/novel-")) {
        return Ok(None);
    }
    validate(&path)?;
    Ok(Some(path))
}

fn search(q: &str) -> ResultOf<BookPage> {
    let result = form_query(
        &format!("{SITE}/wp-admin/admin-ajax.php"),
        &format!("action=searchtax&keyword={}", encode_query_component(q)),
    )?;
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for item in array(&result["data"])? {
        if let Some(path) = work_link(required(&item["link"])?)?
            && seen.insert(path.clone())
        {
            books.push(book(
                &path,
                required(&item["title"])?,
                item["img"].as_str(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

const NEXT: &str = "ul.pager li.next:not(.disabled) a[href]";

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let popular = mode == "popular";
    if (popular || !q.is_empty()) && n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if q.starts_with(&format!("{SITE}/")) {
        return Ok(one_book(details(&work_link(q)?.ok_or(DENIED)?)?));
    }
    if !q.is_empty() {
        return search(q);
    }
    let (route, rows, link) = match (med(), popular) {
        (true, true) => (
            "/".to_owned(),
            "#day-charts .sidebar-comic-block",
            "a.sidebar-comic-block-link, a.comic-block-link",
        ),
        (true, false) => (
            format!("/truyen-moi-cap-nhat/?trang={n}"),
            "div.comic-list-item",
            "a.comic-block-link, a.sidebar-comic-block-link",
        ),
        (false, true) => {
            let page = if matches!(PROFILE, "soaicacomic" | "teamlanhlung") {
                "xem-nhieu-nhat"
            } else {
                "nhieu-xem-nhat"
            };
            (
                format!("/{page}/"),
                "ul.most-views.single-list-comic li.position-relative",
                "p.super-title a[href]",
            )
        }
        (false, false) => (
            if n == 1 {
                "/".into()
            } else {
                format!("/page/{n}/")
            },
            ".col-md-3.col-xs-6.comic-item",
            "a[href]",
        ),
    };
    let doc = document(&format!("{SITE}{route}"))?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for node in doc.select(rows)? {
        for a in node.select(link)? {
            let Some(raw) = a.attr("href").filter(|v| v.contains(prefix())) else {
                continue;
            };
            let Some(path) = work_link(&raw)? else {
                continue;
            };
            if !seen.insert(path.clone()) {
                break;
            }
            let title = if med() {
                field(&node, "h3.sidebar-comic-block-title, h3.comic-block-title")?
            } else if popular {
                Some(a.text())
            } else {
                field(&node, "h3.comic-title")?.or_else(|| a.attr("title"))
            };
            let src = node.select_first("img")?.as_ref().and_then(picture);
            books.push(book(&path, &title.ok_or(BAD)?, src.as_deref())?);
            break;
        }
    }
    let has_next_page = if popular {
        false
    } else if med() {
        doc.select("a[href*='?trang=']")?
            .iter()
            .any(|a| a.text().to_lowercase().contains("sau"))
    } else {
        doc.select_first(NEXT)?.is_some()
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn title(doc: &Node) -> ResultOf<String> {
    field(
        doc,
        if med() {
            "h2.comic-title"
        } else {
            "h2.info-title"
        },
    )?
    .ok_or_else(|| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let key = format!("{SITE}/{path}");
    let doc = document(&format!("{key}/"))?;
    let src = if med() {
        attr(&doc, "div.comic-desc-list meta[itemprop=image]", "content")?.or(doc
            .select_first("div.comic-info-img img, div.chapter-item-img img")?
            .as_ref()
            .and_then(picture))
    } else {
        doc.select_first(".comic-intro img.img-thumbnail")?
            .as_ref()
            .and_then(picture)
    };
    let genres = doc
        .select(if med() {
            "div.comic-desc-tags a[href*='/the-loai/']"
        } else {
            ".comic-info .tags a[href*='/the-loai/']"
        })?
        .iter()
        .map(Node::text)
        .collect();
    let mut author = None;
    for node in doc.select("div.comic-desc-list li, .comic-info li, .comic-info p")? {
        if field(&node, "strong")?.is_some_and(|s| s.contains("Tác giả")) {
            author = field(&node, "span")?;
            break;
        }
    }
    let status = field(&doc, "span.comic-stt")?.and_then(|s| {
        let label = s.to_lowercase();
        if label.contains("đang tiến hành") {
            Some("Ongoing".into())
        } else if label.contains("hoàn thành") || label.contains("trọn bộ") {
            Some("Completed".into())
        } else {
            None
        }
    });
    Ok(BookDetails {
        key,
        title: title(&doc)?,
        cover_url: cover(src.as_deref()),
        author,
        genres,
        status,
        description: field(&doc, ".intro-container")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    validate(path)?;
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n > 1 && med() {
        return Ok(page.into());
    }
    if n > 8 {
        return Err(LIMIT.into());
    }
    let url = if n == 1 {
        format!("{SITE}/{path}/")
    } else {
        format!("{SITE}/{path}/page/{n}/")
    };
    let doc = document(&url)?;
    if doc
        .select_first("form.post-password-form, form#loginform, input[type=password]")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let mut seen = BTreeSet::new();
    let mut dates = Vec::new();
    let (rows, links) = if med() {
        (
            "div.chapter-list div.chapter-item",
            "a.chapter-link[href*='-chap-']",
        )
    } else {
        (".chapter-table table tbody tr", "a.text-capitalize[href]")
    };
    for row in doc.select(rows)? {
        if row
            .select_first(".glyphicon-lock, .fa-lock, .icon-lock")?
            .is_some()
        {
            continue;
        }
        let Some(a) = row.select_first(links)? else {
            continue;
        };
        let raw = a.attr("href").ok_or(BAD)?;
        let id = local_path(&raw)?;
        if id.starts_with("wp-")
            || id.contains("//")
            || raw.contains('?')
            || id.len() + path.len() + "/episode/".len() > 256
        {
            return Err(DENIED.into());
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let name = if med() {
            field(&row, "p.chapter-title")?
        } else {
            field(&a, "span.hidden-sm.hidden-xs")?
        }
        .unwrap_or_else(|| a.text());
        page.chapters.push(chapter(path, &id, &name, None)?);
        dates.push(field(&row, "p.chapter-meta, td.hidden-xs.hidden-sm")?.unwrap_or_default());
    }
    upload_dates(&mut page.chapters, &dates);
    if !med()
        && let Some(next) = attr(&doc, NEXT, "href")?.filter(|s| s != "#")
    {
        if next.contains('?')
            || local_path(&next)?.trim_end_matches('/') != format!("{path}/page/{}", n + 1)
        {
            return Err(DENIED.into());
        }
        page.has_next_page = true;
    }
    Ok(Index {
        page,
        publication: Publication::titled(&title(&doc)?),
    })
}

fn direct(doc: &Node, reader: &str) -> ResultOf<Images> {
    if doc
        .select_first("form.post-password-form, form#loginform, input[type=password]")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let mut nodes = doc.select("#view-chapter img")?;
    if nodes.is_empty() {
        nodes = doc.select(
            ".chapter-content img, .reading-content img, .content-chapter img, .comic-chapter img",
        )?;
    }
    if nodes.is_empty() || nodes.len() > 1024 {
        return Err(BAD.into());
    }
    let mut urls = vec![];
    let mut seen = BTreeSet::new();
    for node in nodes {
        // Unknown data attributes may select protected content over a
        // placeholder src. Do not return a partly decoded chapter.
        let markup = node.outer_html().to_ascii_lowercase();
        if markup.split_ascii_whitespace().any(|a| {
            a.starts_with("data-")
                && !matches!(
                    a.split('=').next(),
                    Some(
                        "data-src"
                            | "data-lazy-src"
                            | "data-srcset"
                            | "data-sizes"
                            | "data-id"
                            | "data-width"
                            | "data-height"
                    )
                )
        }) {
            return Err(DENIED.into());
        }
        let raw = picture(&node).ok_or(DENIED)?;
        let url = image(reader, &raw)?;
        if seen.insert(url.clone()) {
            urls.push(url)
        }
    }
    Ok(Images::Direct(urls))
}

pub fn images(_path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    let html = fetch(&url, false)?;
    if html.contains("đăng nhập</strong> để xem nội dung chương này")
        || html.contains("htmlContent")
        || html.contains("secretOne")
    {
        return Err(DENIED.into());
    }
    direct(&Node::parse(&html)?, &url)
}
