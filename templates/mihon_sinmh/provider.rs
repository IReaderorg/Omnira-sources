//! Keiyoushi SinMH and the 90Manhua and YKMH overrides (Apache-2.0).
use crate::{MOBILE, PHONE_PAGER, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序方式",
    options: &[
        ("按发布排序", "post/"),
        ("按发布排序(逆序)", "-post/"),
        ("按更新排序", "update/"),
        ("按更新排序(逆序)", "-update/"),
        ("按点击排序", "click/"),
        ("按点击排序(逆序)", "-click/"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "categories".into(),
            label: "分类（逗号分隔）".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manhua/")
}

fn path_from(link: &Node) -> ResultOf<String> {
    let raw = link.attr("href").ok_or(BAD)?;
    let path = raw
        .strip_prefix(MOBILE)
        .filter(|s| s.starts_with('/'))
        .unwrap_or(&raw);
    local_path(path)
}

fn category_path(labels: &str) -> ResultOf<String> {
    let mut wanted: std::collections::BTreeSet<_> = labels
        .split([',', '，'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut parts = vec![];
    if !wanted.is_empty() {
        let doc = document(&format!("{SITE}/list/"))?;
        for group in doc.select(".filter-nav > *")? {
            if group.select_first("label")?.is_none() {
                continue;
            }
            for link in group.select("a")? {
                if wanted.remove(link.text().trim()) {
                    let path = href(&link)?;
                    let value = path.strip_prefix("list/").ok_or(BAD)?.trim_end_matches('/');
                    if !value.is_empty() {
                        work_path(value, "")?;
                        parts.push(value.to_owned());
                    }
                    break;
                }
            }
        }
    }
    if !wanted.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(parts.join("-"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if PHONE_PAGER {
        for origin in [SITE, MOBILE] {
            if let Some(suffix) = q.strip_prefix(&format!("{origin}/manhua/")) {
                let slug = suffix.split(['/', '?', '#']).next().ok_or(BAD)?;
                let path = format!("manhua/{slug}/");
                validate(&path)?;
                return Ok(one_book(details(&path)?));
            }
        }
    }
    let url = match mode {
        "popular" => format!("{SITE}/list/click/?page={n}"),
        "latest" => format!("{SITE}/list/update/?page={n}"),
        _ if !q.is_empty() => format!("{SITE}/search/?keywords={}&page={n}", encode(q)),
        _ => {
            let parts = category_path(filter_text(filters, "categories"))?;
            let sort = SORT.selected(filters)?.unwrap_or("post/");
            format!("{SITE}/list/{parts}-/{sort}?page={n}")
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for item in doc.select("#contList > li, li.list-comic")? {
        let link = item.select_first("p > a, h3 > a")?.ok_or(BAD)?;
        let path = path_from(&link)?;
        validate(&path)?;
        let thumb = attr(&item, "img", "src")?.or(attr(&item, "img", "data-src")?);
        books.push(book(&path, &link.text(), thumb.as_deref())?);
    }
    let has_next_page = doc
        .select_first("ul.pagination > li.next:not(.disabled)")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{MOBILE}/{path}"))?;
    let key = format!("{SITE}/{path}");
    let mut genres = vec![];
    let mut author = None;
    let mut status = None;
    if PHONE_PAGER {
        let mut lines = vec![];
        for row in doc.select("dl.pic_zi")? {
            let Some(label) = field(&row, "dt")? else {
                continue;
            };
            let Some(value) = field(&row, "dd")? else {
                continue;
            };
            if label.contains("作者") {
                author = Some(value);
            } else if label.contains("状态") {
                status = Some(value);
            } else if label.contains("类别") || label.contains("地区") {
                genres.push(value);
            } else if label.contains("主题") {
                genres.extend(
                    row.select("dd a")?
                        .iter()
                        .map(|a| a.text().trim_start_matches('#').to_owned()),
                );
            } else if label.contains("别名") {
                lines.push(value);
            }
        }
        lines.extend(field(&doc, "p.txtDesc")?.map(|s| s.trim_start_matches("简介：").to_owned()));
        return Ok(BookDetails {
            key,
            author,
            status,
            genres,
            title: field(&doc, ".view-sub h1.title")?.ok_or(BAD)?,
            cover_url: cover(attr(&doc, "#Cover mip-img", "src")?.as_deref()),
            description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        });
    }
    for row in doc.select(".Introduct_Sub .txtItme")? {
        if row.select_first(".icon01")?.is_some() {
            author = Some(row.text());
        }
        if row.select_first(".icon02")?.is_some() {
            for a in row.select("a")? {
                let value = a.text().trim_start_matches('#').to_owned();
                if matches!(value.as_str(), "连载中" | "已完结") {
                    status = Some(value);
                } else if !genres.contains(&value) {
                    genres.push(value);
                }
            }
        }
    }
    Ok(BookDetails {
        key,
        author,
        genres,
        status,
        title: field(&doc, "#comicName")?.ok_or(BAD)?,
        cover_url: cover(attr(&doc, "#Cover img", "src")?.as_deref()),
        description: field(&doc, "#full-des")?
            .or(field(&doc, "#simple-des")?)
            .map(|s| s.trim_start_matches("介绍:").into()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{MOBILE}/{path}"))?;
        publication.title = field(
            &doc,
            if PHONE_PAGER {
                ".view-sub h1.title"
            } else {
                "#comicName"
            },
        )?;
        let selector = if PHONE_PAGER {
            "ul.Drama"
        } else {
            ".chapter-body"
        };
        for section in doc.select(selector)?.into_iter().rev() {
            let mut links = section.select("li > a")?;
            if PHONE_PAGER {
                links.reverse();
            }
            for link in links {
                let id = path_from(&link)?;
                if id.starts_with("manhua/")
                    && !id
                        .strip_prefix(path.trim_end_matches('/'))
                        .is_some_and(|tail| tail.starts_with('/') && tail.len() > 1)
                {
                    return Err(DENIED.into());
                }
                let title = field(&link, ":scope > :first-child")?.unwrap_or_else(|| link.text());
                chapters.push(chapter(path, &id, &title, None)?);
            }
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

fn phone_image(doc: &Node) -> ResultOf<String> {
    image(MOBILE, &attr(doc, "#chapter-image img", "src")?.ok_or(BAD)?)
}

fn media_host() -> ResultOf<String> {
    let script = fetch(&format!("{SITE}/js/config.js"), false)?;
    let (_, config) = script.split_once("resHost:").ok_or(BAD)?;
    let (_, domains) = config.split_once("domain").ok_or(BAD)?;
    let (_, list) = domains.split_once('[').ok_or(BAD)?;
    let host = list
        .trim_start()
        .strip_prefix('"')
        .and_then(|s| s.split('"').next())
        .ok_or(BAD)?;
    let host = host.trim_end_matches('/');
    if origin(&format!("{host}/"))? != host {
        return Err(DENIED.into());
    }
    Ok(host.into())
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{MOBILE}/{id}"))?;
    if PHONE_PAGER {
        let count = field(&doc, "#k_total")?
            .ok_or(BAD)?
            .parse::<usize>()
            .map_err(|_| BAD)?;
        return match count {
            1 => Ok(Images::Direct(vec![phone_image(&doc)?])),
            2..=1024 => {
                let stem = id.strip_suffix(".html").ok_or(BAD)?.to_owned();
                Ok(Images::Paged(
                    count,
                    Box::new(move |n| {
                        if n == 1 {
                            return phone_image(&doc);
                        }
                        if !(2..=count).contains(&n) {
                            return Err(DENIED.into());
                        }
                        let selected = document(&format!("{MOBILE}/{stem}-{n}.html"))?;
                        phone_image(&selected)
                    }),
                ))
            }
            _ => Err(BAD.into()),
        };
    }
    let body = doc.select_first("body > script")?.ok_or(BAD)?.outer_html();
    let (_, tail) = body.split_once("chapterImages = ").ok_or(BAD)?;
    let (json, rest) = tail.split_once(';').ok_or(BAD)?;
    let value: Value = serde_json::from_str(json).map_err(|_| BAD)?;
    let prefix = rest
        .split_once("chapterPath = \"")
        .and_then(|(_, s)| s.split_once("\";"))
        .map_or("", |(p, _)| p);
    let mut host = None;
    let mut urls = vec![];
    for entry in array(&value)? {
        let file = required(entry)?;
        if file.starts_with("https://") {
            origin(file)?;
            urls.push(file.to_owned());
            continue;
        }
        // A relative filename cannot replace the configured media host.
        if file.starts_with("//") || file.contains("://") {
            return Err(DENIED.into());
        }
        if host.is_none() {
            host = Some(media_host()?);
        }
        let base = host.as_deref().ok_or(BAD)?;
        let rel = if file.starts_with('/') {
            file.to_owned()
        } else {
            format!("/{prefix}{file}")
        };
        let url = image(base, &rel)?;
        if origin(&url)? != base {
            return Err(DENIED.into());
        }
        urls.push(url);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
