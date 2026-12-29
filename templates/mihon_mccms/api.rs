//! Keiyoushi MCCMS API and BikaManhua/TibiuComics overrides (Apache-2.0).
use crate::{BIKA, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("人气", "hits"), ("最新", "addtime"), ("评分", "score")],
};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "状态",
    options: &[("全部", ""), ("连载", "连载"), ("完结", "完结")],
};

pub fn filters() -> Vec<FilterDef> {
    if BIKA {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "题材".into(),
            },
        ]
    } else {
        vec![STATUS.definition(), SORT.definition()]
    }
}

fn clean(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    Ok(path.strip_prefix("index.php/").unwrap_or(&path).into())
}

fn unescape(raw: &str) -> ResultOf<String> {
    Ok(Node::parse(raw)?.text())
}

pub fn validate(path: &str) -> ResultOf<()> {
    if BIKA {
        if path.ends_with(".html") {
            return Err(DENIED.into());
        }
        work_path(path, "")
    } else {
        decimal(path.strip_prefix("comic/").ok_or(DENIED)?).map(|_| ())
    }
}

fn direct(q: &str) -> ResultOf<Option<BookPage>> {
    let link = q.strip_prefix(&format!("{SITE}/")).or_else(|| {
        if BIKA {
            q.strip_prefix("https://www.bikamanhua.com/")
        } else {
            None
        }
    });
    let Some(raw) = link else { return Ok(None) };
    let mut path = local_path(raw)?;
    if BIKA && path.ends_with(".html") {
        work_path(&path, "")?;
        let doc = document(&format!("{SITE}/{path}"))?;
        path = href(&doc.select_first("a.btn-text[href]")?.ok_or(BAD)?)?;
    } else if !BIKA && let Some(suffix) = path.strip_prefix("chapter/") {
        let id = decimal(suffix.split('/').next().ok_or(BAD)?)?;
        path = format!("comic/{id}");
    }
    validate(&path)?;
    Ok(Some(one_book(details(&path)?)))
}

fn genre(label: &str) -> ResultOf<String> {
    for link in document(&format!("{SITE}/category/"))?.select(".cate-box a[href*='/tags/']")? {
        if link.text().trim() == label {
            let path = href(&link)?;
            return Ok(encode(path.rsplit('/').next().ok_or(BAD)?));
        }
    }
    Err(UNSUPPORTED.into())
}

fn search(q: &str, n: u32) -> ResultOf<BookPage> {
    if matches!(q, "." | "..") {
        return Err(UNSUPPORTED.into());
    }
    let url = if n == 1 {
        format!("{SITE}/search?key={}", encode(q))
    } else {
        format!("{SITE}/search/{}/{n}", encode(q))
    };
    let doc = document(&url)?;
    if doc.text().contains("搜索繁忙") {
        return Err("source.rate_limited".into());
    }
    let mut books = vec![];
    for link in doc.select(".cate-rows .item > a.main")? {
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, ".title")?.ok_or(BAD)?,
            attr(&link, "img", "src")?.as_deref(),
        )?);
    }
    let has_next_page = doc.select(".fetch-status a.page")?.iter().any(|a| {
        a.text() == "下一页"
            && a.attr("href")
                .and_then(|s| s.rsplit('/').next()?.parse::<u32>().ok())
                .is_some_and(|page| page > n)
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = direct(q)? {
        return Ok(page);
    }
    if BIKA && !q.is_empty() {
        return search(q, n);
    }
    let mut url = format!("{SITE}/api/data/comic?page={n}&size=30");
    if !q.is_empty() {
        url.push_str(&format!("&key={}", encode(q)));
    }
    if mode == "search"
        && !BIKA
        && let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty())
    {
        url.push_str(&format!("&serialize={}", encode(status)));
    }
    let order = match mode {
        "popular" => "hits",
        "latest" => "addtime",
        _ => SORT.selected(filters)?.unwrap_or("hits"),
    };
    url.push_str(&format!("&order={order}"));
    let tag = filter_text(filters, "genre");
    if BIKA && !tag.is_empty() {
        url.push_str(&format!("&type%5Btags%5D={}", genre(tag)?));
    }
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["data"])? {
        let path = clean(required(&row["url"])?)?;
        validate(&path)?;
        let mut item = book(
            &path,
            &unescape(required(&row["name"])?)?,
            row["pic"].as_str(),
        )?;
        item.author = row["author"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(unescape)
            .transpose()?;
        books.push(item);
    }
    Ok(BookPage {
        has_next_page: books.len() >= 30,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    if BIKA {
        let doc = document(&key)?;
        let hero = doc.select_first(".book-hero")?.ok_or(BAD)?;
        let mut genres = vec![];
        for tag in hero.select(".tags .item")? {
            genres.extend(tag.text().split_whitespace().map(str::to_owned));
        }
        return Ok(BookDetails {
            key,
            title: field(&hero, ".title")?.ok_or(BAD)?,
            status: None,
            genres,
            author: field(&doc, ".book-container__author")?
                .map(|s| s.trim_start_matches("作者：").into()),
            description: field(&doc, ".book-container__detail")?,
            cover_url: cover(attr(&hero, "img.bg", "src")?.as_deref()),
        });
    }
    let id = path.strip_prefix("comic/").ok_or(DENIED)?;
    let info = xhr_json(&format!("{SITE}/index.php/api/data/comicinfo?cid={id}"))?;
    let title = unescape(required(&info["data"]["name"])?)?;
    let data = xhr_json(&format!("{SITE}/api/data/comic?key={}", encode(&title)))?;
    for row in array(&data["data"])? {
        if clean(required(&row["url"])?)? != path {
            continue;
        }
        let genres = array(&row["tags"])?
            .iter()
            .map(|v| unescape(required(v)?))
            .collect::<ResultOf<Vec<_>>>()?;
        return Ok(BookDetails {
            key,
            title: unescape(required(&row["name"])?)?,
            genres,
            author: row["author"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(unescape)
                .transpose()?,
            status: row["serialize"].as_str().map(str::to_owned),
            description: row["content"]
                .as_str()
                .map(unescape)
                .transpose()?
                .map(|s| s.replace("\"br /\"", "\n")),
            cover_url: cover(row["pic"].as_str()),
        });
    }
    Err(BAD.into())
}

fn bika_ids(link: &str) -> ResultOf<(&str, &str)> {
    let raw = link.strip_suffix(".html").ok_or(BAD)?;
    let (parent, id) = raw.split_once('-').ok_or(BAD)?;
    Ok((decimal(parent)?, decimal(id)?))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 && BIKA {
        let doc = document(&format!("{SITE}/{path}"))?;
        let links = doc.select(".episode-list .desc_item > a")?;
        if let Some(first) = links.first() {
            let first_link = href(first)?;
            let (parent, _) = bika_ids(&first_link)?;
            let response = xhr_json(&format!("{SITE}/api/data/chapter?mid={parent}"))?;
            let mut calendar = std::collections::BTreeMap::new();
            for row in array(&response["data"])? {
                if let (Ok(id), Ok(time)) = (required(&row["id"]), required(&row["addtime"])) {
                    calendar.insert(id, time.replace(' ', "T"));
                }
            }
            for link in links.into_iter().rev() {
                let route = href(&link)?;
                let (series, id) = bika_ids(&route)?;
                if parent != series {
                    return Err(DENIED.into());
                }
                dates.push(calendar.get(id).cloned().unwrap_or_default());
                chapters.push(chapter(path, &route, &link.text(), None)?);
            }
        }
    } else if n == 1 {
        let id = path.strip_prefix("comic/").ok_or(DENIED)?;
        let response = xhr_json(&format!("{SITE}/api/comic/chapter?mid={id}"))?;
        for row in array(&response["data"])?.iter().rev() {
            let link = local_path(required(&row["link"])?)?;
            let title = unescape(required(&row["name"])?)?;
            let date = required(&row["addtime"])
                .map(|s| format!("{s}T00:00:00+08:00"))
                .unwrap_or_default();
            dates.push(date);
            chapters.push(chapter(path, &link, &title, None)?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    if BIKA {
        return linked_images(id, "img[data-original]", &["data-original"], false);
    }
    let cid = decimal(id.rsplit('/').next().ok_or(BAD)?)?;
    let data = chapter_json(
        &format!("{SITE}/index.php/api/data/pic?cid={cid}"),
        &format!("{SITE}/{id}"),
    )?;
    if data["code"] != 1 {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for item in array(&data["data"])? {
        pages.push((
            item["xid"].as_u64().ok_or(BAD)?,
            image(SITE, required(&item["img"])?)?,
        ));
    }
    pages.sort_by_key(|(xid, _)| *xid);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
