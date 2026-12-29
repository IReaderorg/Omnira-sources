//! Keiyoushi MCCMSWeb and the ManhuaManga overrides, public HTML only.
//! Never process encrypted page parameters, replay a challenge or change identity.
use crate::{MH03, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "状态",
    options: &[("全部", ""), ("连载", "finish/1"), ("完结", "finish/2")],
};

fn sort() -> Select<'static> {
    let options: &'static [(&str, &str)] = &[
        ("人气", "order/hits"),
        ("最新", "order/addtime"),
        ("评分", "order/score"),
    ];
    Select {
        id: "sort",
        label: "排序",
        options: if MH03 { &options[..2] } else { options },
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        sort().definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "题材".into(),
        },
    ]
}

fn safe(path: &str) -> ResultOf<()> {
    if path.len() > 400
        || path.trim_end_matches('/').split('/').any(|s| {
            s.is_empty()
                || s.starts_with('.')
                || !s.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn validate(path: &str) -> ResultOf<()> {
    if MH03 && !path.starts_with("comic_") {
        return Err(DENIED.into());
    }
    safe(path)
}

fn local(raw: &str) -> ResultOf<String> {
    let raw = raw.strip_prefix(SITE).unwrap_or(raw);
    let path = if MH03 {
        raw
    } else {
        raw.strip_prefix("/index.php").unwrap_or(raw)
    };
    let path = path.strip_prefix('/').ok_or(DENIED)?;
    safe(path)?;
    Ok(path.to_string())
}

fn load(route: &str) -> ResultOf<Node> {
    let doc = document(&format!("{SITE}/{route}"))?;
    if doc.select_first("#code-div")?.is_some() {
        return Err("source.verification".into());
    }
    Ok(doc)
}

fn genre(label: &str) -> ResultOf<String> {
    let doc = load("category/")?;
    let selector = if MH03 {
        ".filter-options"
    } else {
        ".cate-selector, .cy_list_l, .ticai, .stui-screen__list"
    };
    for section in doc.select(selector)? {
        for a in section.select("a[href*='/tags/']")? {
            if a.text().trim() == label {
                let raw = a.attr("href").ok_or(BAD)?;
                let id = raw.rsplit('/').next().ok_or(BAD)?;
                safe(id)?;
                return Ok(format!("tags/{id}"));
            }
        }
    }
    Err(UNSUPPORTED.into())
}

fn direct(raw: &str) -> ResultOf<String> {
    let path = local(raw)?;
    if path.starts_with("chapter_") {
        for script in load(&path)?.select("script[type='application/ld+json']")? {
            let outer = script.outer_html();
            let Some((_, tail)) = outer.split_once('>') else {
                continue;
            };
            let Some((body, _)) = tail.rsplit_once("</script>") else {
                continue;
            };
            let Ok(data) = serde_json::from_str::<Value>(body) else {
                continue;
            };
            if data["@type"] == "BreadcrumbList" {
                let parent = local(required(&data["itemListElement"][1]["item"])?)?;
                validate(&parent)?;
                return Ok(parent);
            }
        }
        return Err(BAD.into());
    }
    validate(&path)?;
    Ok(path)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if MH03 && q.starts_with(&format!("{SITE}/")) {
        if n == 1 {
            let data = details(&direct(q)?)?;
            books.push(BookItem {
                key: data.key,
                title: data.title,
                author: data.author,
                cover_url: data.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let route = if !q.is_empty() {
        format!("search/{}/{n}", encode(q))
    } else {
        let mut pieces = vec!["category".to_string()];
        if let Some(v) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
            pieces.push(v.into());
        }
        let default = if mode == "latest" {
            "order/addtime"
        } else {
            "order/hits"
        };
        pieces.push(sort().selected(filters)?.unwrap_or(default).into());
        if let Some(tag) = filters
            .iter()
            .find(|f| f.id == "genre" && !f.value.trim().is_empty())
        {
            pieces.push(genre(tag.value.trim())?);
        }
        format!("{}/page/{n}", pieces.join("/"))
    };
    let doc = load(&route)?;
    let (cards, anchor, attr) = if MH03 {
        (".comic-list .comic-item", "h3 a", "src")
    } else {
        (".common-comic-item", ".comic__title > a", "data-original")
    };
    for row in doc.select(cards)? {
        let link = row.select_first(anchor)?.ok_or(BAD)?;
        let path = local(&link.attr("href").ok_or(BAD)?)?;
        validate(&path)?;
        let src = row.select_first("img")?.and_then(|el| el.attr(attr));
        books.push(book(&path, &link.text(), src.as_deref())?);
    }
    let has_next_page = if MH03 {
        let next = doc
            .select_first(".pagination a.next")?
            .and_then(|a| a.attr("href"));
        next.is_some()
            && next
                != doc
                    .select_first(".pagination a.on")?
                    .and_then(|a| a.attr("href"))
    } else {
        let links = doc.select("#Pagination a, .NewPages a")?;
        matches!(links.as_slice(), [.., a, b] if a.attr("href") != b.attr("href"))
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = load(path)?;
    let key = format!("{SITE}/{path}");
    if MH03 {
        let info = doc.select_first(".comic-main-info")?.ok_or(BAD)?;
        let tags = info
            .select(".comic-tags .tag")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>();
        let status = match tags.get(1).map(String::as_str) {
            Some("连载" | "连载中") => Some("Ongoing".into()),
            Some("完结" | "已完结") => Some("Completed".into()),
            _ => None,
        };
        let src = doc
            .select_first(".comic-cover-large img")?
            .and_then(|el| el.attr("src"));
        return Ok(BookDetails {
            key,
            title: info
                .select_first("h1")?
                .ok_or(BAD)?
                .text()
                .trim_start_matches('《')
                .trim_end_matches('》')
                .into(),
            author: info
                .select(".stat-item span")?
                .iter()
                .find_map(|el| el.text().split_once("作者：").map(|(_, s)| s.into())),
            genres: tags
                .first()
                .into_iter()
                .flat_map(|s| s.split_whitespace())
                .map(str::to_owned)
                .collect(),
            description: doc
                .select_first(".comic-description p")?
                .map(|el| el.text()),
            cover_url: cover(src.as_deref()),
            status,
        });
    }
    let info = doc.select_first(".de-info__box")?.ok_or(BAD)?;
    let src = info.select_first("img")?.and_then(|el| el.attr("src"));
    Ok(BookDetails {
        key,
        title: info.select_first(".comic-title")?.ok_or(BAD)?.text(),
        author: info.select_first(".name")?.map(|el| el.text()),
        genres: info
            .select(".comic-status a")?
            .iter()
            .map(Node::text)
            .collect(),
        description: info.select_first(".intro-total")?.map(|el| el.text()),
        cover_url: cover(src.as_deref()),
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let selector = if MH03 {
            "#chapter-list .chapter-item > a"
        } else {
            ".chapter__list-box > li > a"
        };
        for a in load(path)?.select(selector)?.into_iter().rev() {
            let id = local(&a.attr("href").ok_or(BAD)?)?;
            chapters.push(chapter(path, &id, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    safe(id)?;
    let attr = if MH03 { "data-src" } else { "data-original" };
    let mut urls = vec![];
    for img in load(id)?.select(&format!("img[{attr}]"))? {
        urls.push(image(SITE, &img.attr(attr).ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
