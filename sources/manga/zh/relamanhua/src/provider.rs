use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("更新時間 ↓", "-datetime_updated"),
        ("更新時間 ↑", "datetime_updated"),
        ("熱度 ↓", "-popular"),
        ("熱度 ↑", "popular"),
    ],
};
const THEME: Select<'static> = Select {
    id: "theme",
    label: "題材",
    options: &[
        ("全部", ""),
        ("愛情", "aiqing"),
        ("歡樂向", "huanlexiang"),
        ("冒險", "maoxian"),
        ("奇幻", "qihuan"),
        ("百合", "baihe"),
        ("校园", "xiaoyuan"),
        ("科幻", "kehuan"),
        ("東方", "dongfang"),
        ("耽美", "danmei"),
        ("格鬥", "gedou"),
        ("TL", "teenslove"),
        ("生活", "shenghuo"),
        ("轻小说", "qingxiaoshuo"),
        ("其他", "qita"),
        ("悬疑", "xuanyi"),
        ("萌系", "mengxi"),
        ("神鬼", "shengui"),
        ("职场", "zhichang"),
        ("治愈", "zhiyu"),
        ("节操", "jiecao"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), THEME.definition()]
}

const ALIASES: &[&str] = &[
    "https://m.2024manga.com",
    "https://www.2024manga.com",
    "https://2024manga.com",
    "https://m.manga2026.xyz",
    "https://www.manga2026.xyz",
    "https://manga2026.xyz",
];

const ROOT: &str = "v2h5/details/comic/";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, ROOT)
}

fn api(route: &str) -> ResultOf<Value> {
    let mut response = xhr_json(&format!("https://api.manga2026.xyz/api/v3/{route}"))?;
    match response["code"].as_u64() {
        Some(200) => Ok(response["results"].take()),
        Some(401 | 403) => Err(DENIED.into()),
        _ => Err(BAD.into()),
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = ALIASES
        .iter()
        .find_map(|site| q.strip_prefix(*site)?.strip_prefix('/'))
    {
        let slug = [ROOT, "comic/", "v2h5/comicContent/"]
            .iter()
            .find_map(|prefix| raw.strip_prefix(*prefix))
            .ok_or(DENIED)?
            .split(['/', '?'])
            .next()
            .ok_or(BAD)?;
        let path = format!("{ROOT}{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut route = if q.is_empty() {
        let sort = match mode {
            "popular" => "-popular",
            "latest" => "-datetime_updated",
            _ => SORT.selected(filters)?.unwrap_or("-datetime_updated"),
        };
        let mut url = format!("comics?free_type=1&ordering={sort}");
        if let Some(theme) = THEME.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&theme={theme}"));
        }
        url
    } else {
        format!("search/comic?platform=1&q={}&q_type=", encode(q))
    };
    route.push_str(&format!("&limit=30&offset={}", (n - 1) * 30));
    let result = api(&route)?;
    let mut books = vec![];
    for row in array(&result["list"])? {
        let path = format!("{ROOT}{}", required(&row["path_word"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["name"])?, row["cover"].as_str())?);
    }
    let offset = result["offset"].as_u64().ok_or(BAD)?;
    let more = offset.saturating_add(books.len() as u64) < result["total"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn comic(slug: &str) -> ResultOf<Value> {
    let result = api(&format!("comic2/{slug}?platform=1"))?;
    if result["comic"]["path_word"] != slug {
        return Err(DENIED.into());
    }
    Ok(result)
}

fn names(row: &Value, field: &str) -> Vec<String> {
    row[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect()
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let result = comic(path.strip_prefix(ROOT).ok_or(DENIED)?)?;
    let row = &result["comic"];
    let names_list = names(row, "author");
    let genres = ["theme", "females", "males"]
        .iter()
        .flat_map(|field| names(row, field))
        .collect();
    let description: Vec<_> = [
        &row["region"]["display"],
        &row["restrict"]["display"],
        &row["brief"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        genres,
        author: (!names_list.is_empty()).then(|| names_list.join(", ")),
        cover_url: cover(row["cover"].as_str()),
        description: (!description.is_empty()).then(|| description.join("\n")),
        status: match row["status"]["value"].as_u64() {
            Some(0) => Some("連載中".into()),
            Some(1) => Some("已完結".into()),
            _ => None,
        },
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let slug = path.strip_prefix(ROOT).ok_or(DENIED)?;
    let result = comic(slug)?;
    let groups = result["groups"].as_object().ok_or(BAD)?;
    let mut chapters = vec![];
    let mut budget = 10usize;
    for group in groups.values() {
        let key = required(&group["path_word"])?;
        work_path(key, "")?;
        let mut items = vec![];
        loop {
            budget = budget.checked_sub(1).ok_or(LIMIT)?;
            let data = api(&format!(
                "comic/{slug}/group/{key}/chapters?limit=500&offset={}",
                items.len()
            ))?;
            let list = array(&data["list"])?;
            for row in list {
                if row["comic_path_word"] != slug {
                    return Err(DENIED.into());
                }
                let uuid = required(&row["uuid"])?;
                work_path(uuid, "")?;
                let mut title = required(&row["name"])?.to_string();
                if key != "default" {
                    title = format!("{}：{title}", required(&group["name"])?);
                }
                items.push(chapter(path, &format!("{slug}/{uuid}"), &title, None)?);
            }
            if items.len() as u64 >= data["total"].as_u64().ok_or(BAD)? {
                break;
            }
            if list.is_empty() {
                return Err(BAD.into());
            }
        }
        chapters.extend(items.into_iter().rev());
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (slug, uuid) = id.split_once('/').ok_or(DENIED)?;
    if path.strip_prefix(ROOT) != Some(slug) {
        return Err(DENIED.into());
    }
    let result = api(&format!("comic/{slug}/chapter/{uuid}?platform=1"))?;
    if result["is_lock"] != false {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&result["chapter"]["contents"])? {
        urls.push(image(SITE, required(&page["url"])?)?);
    }
    Ok(Images::Direct(urls))
}
