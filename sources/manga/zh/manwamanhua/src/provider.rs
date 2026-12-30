use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

#[derive(Default)]
pub struct Preferences;
impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![Field {
            key: "pref_dedupe_taiwan".into(),
            kind: "switch".into(),
            label: "隐藏重复的台版章节".into(),
            hint: Some("同一章节另有非台版时，不显示台版".into()),
            defaults: vec!["false".into()],
            ..Field::default()
        }]
    }
}

const TAIWAN: &str = "台版";

// A note on the regular edition may describe a correction. Remove only a
// complete trailing note for comparison, never from the displayed name.
fn regular_name(title: &str) -> &str {
    let Some(rest) = title.strip_suffix([')', '）']) else {
        return title;
    };
    let Some((name, note)) = rest.rsplit_once(['(', '（']) else {
        return title;
    };
    if note.contains([')', '）']) {
        title
    } else {
        name.trim_end()
    }
}

fn taiwan_name(mut title: &str) -> String {
    let mut name = String::new();
    while let Some((before, rest)) = title.split_once(['(', '（']) {
        let Some((note, after)) = rest.split_once([')', '）']) else {
            break;
        };
        if note.contains(TAIWAN) {
            name.push_str(before.trim_end());
        } else {
            name.push_str(&title[..title.len() - after.len()]);
        }
        title = after;
    }
    name.push_str(title);
    name
}

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("热门", "3"), ("更新", "0"), ("新作", "1")],
};
const FIELD: Select<'static> = Select {
    id: "field",
    label: "搜索范围",
    options: &[("标题", "keyword"), ("作者", "author"), ("标签", "tags")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "状态",
    options: &[("全部", "-1"), ("连载中", "0"), ("已完结", "1")],
};
const AREA: Select<'static> = Select {
    id: "area",
    label: "地区",
    options: &[
        ("全部", "0"),
        ("韩国", "2"),
        ("日漫", "3"),
        ("国漫", "4"),
        ("台漫", "5"),
        ("其他", "6"),
        ("未分类", "1"),
    ],
};
const LEVEL: Select<'static> = Select {
    id: "level",
    label: "等级",
    options: &[("全部", "0"), ("普通", "1"), ("VIP無码", "2")],
};
const DAY: Select<'static> = Select {
    id: "day",
    label: "更新日",
    options: &[
        ("全部", "0"),
        ("周一", "1"),
        ("周二", "2"),
        ("周三", "3"),
        ("周四", "4"),
        ("周五", "5"),
        ("周六", "6"),
        ("周日", "7"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FIELD.definition(),
        STATUS.definition(),
        AREA.definition(),
        LEVEL.definition(),
        DAY.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "标签".into(),
        },
    ]
}

const ALIASES: &[&str] = &[
    "https://manwacx.cc",
    "https://manwadz.cc",
    "https://manwads.cc",
    "https://manwabb.cc",
    "https://manwacn.cc",
    "https://manwarr.cc",
    "https://manwaxu.cc",
    "https://manwayy.cc",
    "https://manwazz.cc",
    "https://mwmwbu.cc",
    "https://mwmwff.cc",
];

fn number(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix("comic/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    number(path).map(|_| ())
}

fn decode(s: &str) -> ResultOf<String> {
    let html = format!("<p>{}</p>", s.replace('<', "&lt;"));
    Ok(field(&Node::parse(&html)?, "p")?.unwrap_or_default())
}

fn author(row: &Value) -> ResultOf<Option<String>> {
    let raw = decode(row["author"].as_str().unwrap_or(""))?;
    let names = raw
        .split([',', '，'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    Ok((!names.is_empty()).then(|| names.join(", ")))
}

fn tags(input: &str) -> ResultOf<String> {
    if input.is_empty() {
        return Ok(String::new());
    }
    let doc = document(&format!("{SITE}/cate/"))?;
    let mut result = vec![];
    let mut missing: std::collections::BTreeSet<_> =
        input.split([',', '，']).map(str::trim).collect();
    for el in doc.select(".ctag a[href^='/cate/'][data-value]")? {
        if missing.remove(el.text().as_str()) {
            let path = href(&el)?;
            let slug = path.rsplit('/').next().ok_or(BAD)?;
            work_path(slug, "")?;
            result.push(slug.to_string());
        }
    }
    if !missing.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(result.join("-"))
}

fn list(n: u32, sort: i32, filters: &[FilterValue]) -> ResultOf<Value> {
    let selected = |def: &Select<'_>, default: i32| -> ResultOf<i32> {
        match def.selected(filters)? {
            Some(s) => s.parse::<i32>().map_err(|_| BAD.into()),
            None => Ok(default),
        }
    };
    let path = format!("api/cate/{}", tags(filter_text(filters, "tags"))?);
    let body = serde_json::json!({
        "page": {"page":n, "pageSize":36}, "sort":sort,
        "comic":{"status":selected(&STATUS, -1)?, "day":selected(&DAY, 0)?,
                 "level":selected(&LEVEL, 0)?, "areaId":selected(&AREA, 0)?}
    });
    post_query(&path, body, Some(&format!("{SITE}/cate/")))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = ALIASES
        .iter()
        .find_map(|host| q.strip_prefix(*host)?.strip_prefix("/comic/"))
    {
        let id = decimal(raw.split(['/', '?', '#']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(&format!("comic/{id}"))?));
    }
    let (response, size) = if q.is_empty() {
        let sort = match mode {
            "popular" => 3,
            "latest" => 0,
            _ => SORT
                .selected(filters)?
                .unwrap_or("3")
                .parse()
                .map_err(|_| BAD)?,
        };
        (list(n, sort, filters)?, 36)
    } else {
        let field = FIELD.selected(filters)?.unwrap_or("keyword");
        let url = format!(
            "{SITE}/api/search?type=mh&page={n}&pageSize=20&{field}={}",
            encode(q)
        );
        (chapter_json(&url, &format!("{SITE}/search/"))?, 20)
    };
    let data = &response["data"];
    let mut books = vec![];
    for row in array(&data["list"])? {
        let id = if q.is_empty() {
            decimal(required(&row["url"])?.rsplit('/').next().ok_or(BAD)?)?.to_owned()
        } else {
            row["id"].as_u64().ok_or(BAD)?.to_string()
        };
        let path = format!("comic/{id}");
        validate(&path)?;
        let src = row["cover"]
            .as_str()
            .or(row["pic"].as_str())
            .filter(|s| !s.contains("/en_images/"));
        let mut item = book(&path, &decode(required(&row["title"])?)?, src)?;
        item.author = author(row)?;
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * size < data["total"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let response = chapter_json(&format!("{SITE}/api/{path}"), &key)?;
    let row = &response["data"];
    if row["id"].as_u64().ok_or(BAD)?.to_string() != number(path)? {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    match row["areaId"].as_u64() {
        Some(2) => genres.push("韩漫".to_string()),
        Some(3) => genres.push("日漫".to_string()),
        Some(4) => genres.push("国漫".to_string()),
        Some(5) => genres.push("台漫".to_string()),
        _ => {}
    }
    for tag in decode(row["tags"].as_str().unwrap_or(""))?
        .split(',')
        .map(str::trim)
    {
        if !tag.is_empty() && !genres.iter().any(|s| s == tag) {
            genres.push(tag.into());
        }
    }
    Ok(BookDetails {
        key,
        title: decode(required(&row["title"])?)?,
        author: author(row)?,
        genres,
        cover_url: cover(row["cover"].as_str().filter(|s| !s.contains("/en_images/"))),
        description: row["intro"].as_str().map(decode).transpose()?,
        status: match row["status"].as_i64() {
            Some(1) => Some("连载中".into()),
            Some(0) => Some("已完结".into()),
            _ => None,
        },
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let response = chapter_json(
        &format!("{SITE}/api/{path}/chapters"),
        &format!("{SITE}/{path}"),
    )?;
    let mut rows = vec![];
    for row in array(&response["data"]["list"])? {
        if row["comicId"].as_u64().ok_or(BAD)?.to_string() != number(path)? {
            return Err(DENIED.into());
        }
        let id = row["id"].as_u64().ok_or(BAD)?;
        let mut item = chapter(
            path,
            &id.to_string(),
            &decode(required(&row["title"])?)?,
            None,
        )?;
        item.date_upload = row["createTime"].as_i64().and_then(|v| v.checked_mul(1000));
        rows.push((row["sortId"].as_f64().ok_or(BAD)?, id, item));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    if settings::get("pref_dedupe_taiwan").as_deref() == Some("true") {
        let names = rows
            .iter()
            .map(|(_, _, c)| c.title.as_str())
            .filter(|s| !s.contains(TAIWAN))
            .flat_map(|s| [s.to_owned(), regular_name(s).to_owned()])
            .collect::<std::collections::BTreeSet<_>>();
        rows.retain(|(_, _, c)| {
            !c.title.contains(TAIWAN) || !names.contains(&taiwan_name(&c.title))
        });
    }
    let mut chapters = Vec::with_capacity(rows.len());
    for (_, _, item) in rows {
        if item.title.contains(TAIWAN) {
            publication.credit(&item, Some(TAIWAN));
        }
        chapters.push(item);
    }
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    decimal(id)?;
    let mut urls = vec![];
    let mut total = None;
    for n in 1..=8 {
        let url = format!("{SITE}/api/comic/image/{id}?page={n}&page_size=100&image_source=");
        let response = chapter_json(&url, &format!("{SITE}/{path}/{id}"))?;
        let data = &response["data"];
        let count = data["pagination"]["total_pages"].as_u64().ok_or(BAD)?;
        if count > 8 {
            return Err(LIMIT.into());
        }
        if count == 0 || total.replace(count).is_some_and(|prev| prev != count) {
            return Err(BAD.into());
        }
        for row in array(&data["images"])? {
            if row["width"].as_i64().ok_or(BAD)? == -1 {
                continue;
            }
            let url = image(SITE, required(&row["url"])?)?;
            if url.contains("/en_images/") {
                return Err(DENIED.into());
            }
            urls.push(url);
        }
        if count == n {
            return Ok(Images::Direct(urls));
        }
    }
    Err(LIMIT.into())
}
