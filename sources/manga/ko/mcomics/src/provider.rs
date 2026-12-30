//! Keiyoushi Mcomics.kt, Dto.kt and Filters.kt. Only non-adult works and
//! expressly free, anonymous chapters. No account lookup, purchase or session.
use crate::{API, SITE, reader::*};
use omnira_source_sdk::{host::http, templates::catalog::Select};
use serde_json::json;

const TYPE: Select<'static> = Select {
    id: "type",
    label: "종류",
    options: &[("전체", "A"), ("웹툰", "C"), ("만화", "CA")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[("인기순", "P"), ("업데이트순", "U")],
};
const ENDED: Select<'static> = Select {
    id: "end",
    label: "완결만 보기",
    options: &[("전체", "n"), ("완결", "y")],
};
pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), SORT.definition(), ENDED.definition()]
}

fn split(path: &str) -> ResultOf<(&'static str, &str)> {
    let (kind, id) = path.split_once('/').ok_or(DENIED)?;
    let menu = match kind {
        "webtoonComic" => "1",
        "cartoon" => "5",
        _ => return Err(DENIED.into()),
    };
    Ok((menu, decimal(id)?))
}
pub fn validate(path: &str) -> ResultOf<()> {
    split(path).map(|_| ())
}

fn api(route: &str, body: Option<Value>) -> ResultOf<Value> {
    let url = format!("{API}/api/user/{route}");
    let mut req = if let Some(value) = body {
        let mut req = HostHttpRequest::post(url, value.to_string());
        req.headers
            .insert("Content-Type".into(), "application/json".into());
        req
    } else {
        HostHttpRequest::get(url)
    };
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("X-Response-Version".into(), "2".into());
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    let res = http::request(&req)?;
    if res.final_url != req.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() <= 2 * 1024 * 1024 => {}
        200 => return Err(LIMIT.into()),
        401 | 403 => return Err(DENIED.into()),
        404 => return Err("source.removed".into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let mut dto: Value = serde_json::from_str(&res.body).map_err(|_| BAD)?;
    if !dto["data"].is_object() {
        return Err(DENIED.into());
    }
    Ok(dto["data"].take())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = SORT
        .selected(filters)?
        .unwrap_or(if mode == "latest" { "U" } else { "P" });
    let kind = TYPE.selected(filters)?.unwrap_or("A");
    let end = ENDED.selected(filters)?.unwrap_or("n");
    let mut body = json!({"type":kind,"adult":"n","isEnd":end,"pageNum":n,"pageSize":40});
    let route = if q.is_empty() {
        body["sort"] = Value::from(sort);
        body["tagIds"] = json!([]);
        "search/by-tags"
    } else {
        body["orders"] = Value::from(sort);
        body["title"] = Value::from(q);
        "search"
    };
    let data = api(route, Some(body))?;
    let lists = if q.is_empty() {
        vec![&data]
    } else {
        array(&data["list"])?.iter().collect::<Vec<_>>()
    };
    let mut books = vec![];
    let mut count = 0;
    let mut seen = std::collections::BTreeSet::new();
    for group in lists {
        for row in array(&group["list"])? {
            count += 1;
            if count > 256 {
                return Err(LIMIT.into());
            }
            if row["adultYn"] != false {
                continue;
            }
            let section = match row["menucode"].as_str() {
                Some("1") => "webtoonComic",
                Some("5") => "cartoon",
                _ => continue,
            };
            let id = row["mainId"].as_u64().ok_or(BAD)?;
            let path = format!("{section}/{id}");
            validate(&path)?;
            if seen.insert(path.clone()) {
                books.push(book(
                    &path,
                    required(&row["title"])?,
                    row["image"].as_str(),
                )?);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: count >= 40,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let (kind, id) = split(path)?;
    let row = api(&format!("cartoon/detail/{kind}/{id}"), None)?;
    if row["isAdult"] != "n"
        || row
            .get("mainId")
            .is_some_and(|v| v.as_u64().map(|n| n.to_string()).as_deref() != Some(id))
    {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut authors = vec![];
    for key in ["writer", "originWriter"] {
        if let Ok(name) = required(&row[key])
            && !authors.contains(&name)
        {
            authors.push(name)
        }
    }
    let mut genres = vec![];
    if let Ok(name) = required(&row["genre"]) {
        genres.push(name.to_owned())
    }
    if let Some(tags) = row["tagInfo"].as_array() {
        for item in tags {
            if let Ok(label) = required(&item["name"])
                && !genres.iter().any(|s| s == label)
            {
                genres.push(label.to_owned())
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: required(&row["series"]).ok().map(|s| {
            if s == "완결" {
                "Completed".into()
            } else {
                "Ongoing".into()
            }
        }),
        cover_url: cover(
            row["widthImage"]
                .as_str()
                .or_else(|| row["verticalImage"].as_str()),
        ),
        genres,
        description: row["info"].as_str().map(str::to_owned),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let row = series(path)?;
        publication = Publication::titled(required(&row["title"])?);
        let mut labels = vec![];
        for item in array(&row["list"])?.iter().rev() {
            if item["isFree"] != "y" || item["isLogin"] != "n" || item["isAdult"] != "n" {
                continue;
            }
            let id = item["cartoonFileInfoId"].as_u64().ok_or(BAD)?.to_string();
            let mut title = required(&item["title"])?.to_owned();
            let number = title
                .split_once(['화', '회'])
                .and_then(|(part, _)| part.replace('-', ".").parse::<f32>().ok());
            if let Ok(s) = required(&item["subTitle"]) {
                title.push_str(" - ");
                title.push_str(s)
            }
            chapters.push(chapter(path, decimal(&id)?, &title, number)?);
            labels.push(
                item["mcOpenDate"]
                    .as_str()
                    .filter(|s| s.len() == 19 && s.is_ascii() && s.as_bytes()[10] == b' ')
                    .map(|s| format!("{}T{}+09:00", &s[..10], &s[11..]))
                    .unwrap_or_default(),
            );
        }
        upload_dates(&mut chapters, &labels);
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
    let row = api(&format!("cartoon/file/{}", decimal(id)?), None)?;
    let text = row["list"][0]["sequent"].as_str().ok_or(DENIED)?;
    let pages: Value = serde_json::from_str(text).map_err(|_| BAD)?;
    let entries = array(&pages)?;
    if entries.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(
        entries
            .iter()
            .map(|s| image(SITE, required(s)?))
            .collect::<ResultOf<_>>()?,
    ))
}
