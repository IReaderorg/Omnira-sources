use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("相关度", ""),
        ("最近更新", "latest"),
        ("最多阅读", "most_read"),
        ("最多收藏", "most_bookmarked"),
        ("最多点赞", "most_liked"),
    ],
};
const FINISHED: Select<'static> = Select {
    id: "finished",
    label: "连载状态",
    options: &[("全部", ""), ("连载中", "false"), ("完结", "true")],
};

const LANGUAGES: &[(&str, &str)] = &[
    ("zh_cn", "简体中文"),
    ("zh_tw", "繁体中文"),
    ("ja", "日语"),
    ("ko", "韩语"),
    ("en", "英语"),
    ("other", "其他"),
];

pub fn filters() -> Vec<FilterDef> {
    let mut fields = vec![SORT.definition(), FINISHED.definition()];
    for (id, label) in [
        ("categories", "分类（逗号分隔）"),
        ("tags", "标签（逗号分隔）"),
        ("translationTeams", "汉化组（逗号分隔）"),
    ] {
        fields.push(FilterDef::Text {
            id: id.into(),
            label: label.into(),
        });
    }
    for &(id, name) in LANGUAGES {
        fields.push(FilterDef::Select {
            id: id.into(),
            label: name.into(),
            options: vec!["不限".into(), "选择".into()],
        });
    }
    fields
}

fn hua(path: &str) -> ResultOf<&str> {
    let code = path.strip_prefix("zh-CN/comics/").ok_or(DENIED)?;
    decimal(code.strip_prefix("HC").ok_or(DENIED)?)?;
    Ok(code)
}

pub fn validate(path: &str) -> ResultOf<()> {
    hua(path).map(|_| ())
}

fn comic_id(raw: &str) -> ResultOf<&str> {
    if raw.len() != 24
        || !raw
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn lookup(code: &str) -> ResultOf<String> {
    let response = xhr_json(&format!("{SITE}/api/bff/comic-search?query={code}"))?;
    let item = array(&response["data"]["comics"])?
        .iter()
        .find(|v| v["huaCode"] == code)
        .ok_or("source.removed")?;
    Ok(comic_id(required(&item["id"])?)?.into())
}

fn listing(mode: &str, q: &str, filters: &[FilterValue]) -> ResultOf<String> {
    let mut args = vec![];
    if mode == "search" {
        if !q.is_empty() {
            args.push(format!("query={}", encode(q)));
        }
        if let Some(value) = FINISHED.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("finished={value}"));
        }
        for key in ["categories", "languages", "tags", "translationTeams"] {
            if key == "languages" {
                for &(id, _) in LANGUAGES {
                    if filter_text(filters, id) == "选择" {
                        args.push(format!("languages={id}"));
                    }
                }
            } else {
                for term in filter_text(filters, key)
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push(format!("{key}={}", encode(term)));
                }
            }
        }
    }
    let sort = match mode {
        "popular" => "most_read",
        "latest" => "updated",
        _ => SORT
            .selected(filters)?
            .filter(|s| !s.is_empty())
            .unwrap_or(if q.is_empty() {
                "most_read"
            } else {
                "relevance"
            }),
    };
    if args.is_empty() {
        Ok(format!("{SITE}/api/bff/comics?pageSize=25&sort={sort}"))
    } else {
        Ok(format!(
            "{SITE}/api/bff/comic-search?pageSize=25&sort={sort}&{}",
            args.join("&")
        ))
    }
}

// Rebuild each cursor chain within the operation. Never accept continuation
// data from an arbitrary work or a previous set of filters.
fn visit(
    base: String,
    mut consume: impl FnMut(&Value, u32, bool) -> ResultOf<bool>,
) -> ResultOf<()> {
    let mut url = base.clone();
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=8 {
        let response = xhr_json(&url)?;
        let data = &response["data"];
        let next = data["nextPageToken"].as_str().filter(|s| !s.is_empty());
        if !consume(data, page, next.is_some())? {
            return Ok(());
        }
        let Some(token) = next else { return Ok(()) };
        if token.len() > 1024 || !seen.insert(token.to_owned()) {
            return Err(BAD.into());
        }
        url = format!("{base}&pageToken={}", encode(token));
    }
    Err(LIMIT.into())
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("zh-CN/comics/{}", required(&row["huaCode"])?);
    validate(&path)?;
    let src = row["thumbnailUrl"]
        .as_str()
        .map(|s| s.replace("_thumb.", "_read."));
    let mut item = book(&path, required(&row["title"])?, src.as_deref())?;
    let authors = texts(&row["authors"])?;
    item.author = (!authors.is_empty()).then(|| authors.join(", "));
    Ok(item)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/"))
        && let Some((_, tail)) = raw.split_once("comics/")
    {
        let part = tail.split('/').next().ok_or(DENIED)?;
        let path = format!("zh-CN/comics/{part}");
        return Ok(one_book(if comic_id(part).is_ok() {
            by_id(part)?
        } else {
            details(&path)?
        }));
    }
    let mut books = vec![];
    let mut has_next_page = false;
    visit(listing(mode, q, filters)?, |data, page, more| {
        if page < n {
            return Ok(true);
        }
        for row in array(&data["comics"])? {
            books.push(card(row)?);
        }
        has_next_page = more;
        Ok(false)
    })?;
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn texts(value: &Value) -> ResultOf<Vec<String>> {
    if value.is_null() {
        return Ok(vec![]);
    }
    array(value)?
        .iter()
        .map(|v| required(v).map(str::to_owned))
        .collect()
}

fn by_id(id: &str) -> ResultOf<BookDetails> {
    let response = xhr_json(&format!("{SITE}/api/bff/comics/{id}"))?;
    let row = &response["data"]["comic"];
    if row["id"] != id {
        return Err(BAD.into());
    }
    let item = card(row)?;
    let mut genres = texts(&row["categories"])?;
    for tag in texts(&row["tags"])? {
        if !genres.contains(&tag) {
            genres.push(tag);
        }
    }
    let mut info = vec![];
    info.extend(row["description"].as_str().map(str::to_owned));
    info.push(format!("花号 {}", required(&row["huaCode"])?));
    info.extend(texts(&row["translationTeams"])?);
    info.extend(
        response["data"]["creator"]["displayName"]
            .as_str()
            .map(str::to_owned),
    );
    for lang in texts(&row["languages"])? {
        info.push(
            LANGUAGES
                .iter()
                .find(|(code, _)| *code == lang)
                .map_or(lang, |(_, name)| name.to_string()),
        );
    }
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        genres,
        description: Some(info.join("\n\n")),
        status: Some(
            if row["finished"] == true {
                "Completed"
            } else {
                "Ongoing"
            }
            .into(),
        ),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    by_id(&lookup(hua(path)?)?)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let comic = lookup(hua(path)?)?;
        let url = format!("{SITE}/api/bff/episodes?comicId={comic}&sortOrder=desc&pageSize=25");
        visit(url, |data, _, _| {
            for row in array(&data["episodes"])? {
                if row["comicId"] != comic {
                    return Err(DENIED.into());
                }
                let id = required(&row["id"])?;
                work_path(id, "")?;
                chapters.push(chapter(path, id, required(&row["title"])?, None)?);
            }
            Ok(true)
        })?;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let mut urls = vec![];
    let url = format!(
        "{SITE}/api/bff/comic-pages?episodeId={}&pageSize=25&mediaSize=read_hd",
        encode(id)
    );
    visit(url, |data, _, _| {
        for page in array(&data["pages"])? {
            let src = required(&page["mediaUrl"])?;
            origin(src)?;
            urls.push(src.to_owned());
        }
        Ok(true)
    })?;
    Ok(Images::Direct(urls))
}
