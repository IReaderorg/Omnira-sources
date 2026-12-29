use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("最近更新", ""), ("隨機排序", "random/")],
};
const TAG: Select<'static> = Select {
    id: "tag",
    label: "人氣標籤",
    options: &[
        ("全部", ""),
        ("全彩", "full color"),
        ("巨乳", "big breasts"),
        ("黑絲 / 白襪", "stockings"),
        ("NTR", "netorare"),
        ("足交 / 腳交", "footjob"),
        ("眼鏡控", "glasses"),
        ("口交", "blowjob"),
        ("亂倫", "incest"),
        ("熟女 / 人妻", "milf"),
        ("同志 BL", "yaoi"),
        ("黑肉", "dark skin"),
        ("泳裝", "swimsuit"),
        ("手淫", "masturbation"),
        ("肌肉", "muscle"),
        ("姐姐 / 妹妹", "sister"),
        ("捆綁", "bondage"),
        ("調教", "femdom"),
        ("催眠", "mind control"),
        ("露出", "exhibitionism"),
        ("群交", "group"),
        ("肛交", "anal"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), TAG.definition()]
}

use crate::svelte::Table;

const CDN: &str = "https://h-comic.link/api";

pub fn validate(path: &str) -> ResultOf<()> {
    let title = path
        .strip_prefix("comics/")
        .and_then(|s| s.strip_suffix("/1"))
        .ok_or(DENIED)?;
    work_path(&title.replace('+', "%20"), "")
}

fn table(route: &str) -> ResultOf<Table> {
    let mut data = xhr_json(&format!("{SITE}/{route}"))?;
    Table::from_node(
        data.get_mut("nodes")
            .and_then(|v| v.get_mut(1))
            .ok_or(BAD)?,
    )
}

fn title<'a>(data: &'a Table, row: &Value) -> ResultOf<&'a str> {
    data.string(data.at(&row["title"])?, "display")
        .ok_or_else(|| BAD.into())
}

fn path_for(raw: &str) -> ResultOf<String> {
    let name = encode(raw)
        .replace("%20", "+")
        .replace('~', "%7E")
        .replace("%2A", "*");
    let path = format!("comics/{name}/1");
    validate(&path)?;
    Ok(path)
}

fn media(data: &Table, row: &Value) -> ResultOf<String> {
    let source = data.string(row, "comic_source").ok_or(BAD)?;
    let id = data.string(row, "media_id").ok_or(BAD)?;
    work_path(source, "")?;
    work_path(id, "")?;
    Ok(format!("{CDN}/{source}/{id}"))
}

fn tags(data: &Table, row: &Value) -> ResultOf<Vec<(String, String)>> {
    let mut result = vec![];
    for pos in array(data.at(&row["tags"])?)? {
        let tag = data.at(pos)?;
        let name = data.string(tag, "name").ok_or(BAD)?;
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "lolicon" | "shotacon" | "schoolgirl uniform" | "bestiality" | "underage"
        ) {
            return Err(DENIED.into());
        }
        let label = data.string(tag, "name_zh").unwrap_or(name);
        result.push((data.string(tag, "type").ok_or(BAD)?.into(), label.into()));
    }
    Ok(result)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let url = match mode {
        "popular" => "random/__data.json".into(),
        "latest" => format!("__data.json?page={n}"),
        _ => {
            let prefix = SORT.selected(filters)?.unwrap_or("");
            let tag = TAG.selected(filters)?.unwrap_or("");
            format!(
                "{prefix}__data.json?tag={}&q={}&page={n}",
                encode(tag),
                encode(q)
            )
        }
    };
    let data = table(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for pos in array(data.root("comics")?)? {
        let row = data.at(pos)?;
        if tags(&data, row).is_err() {
            continue;
        }
        let name = title(&data, row)?;
        let path = path_for(name)?;
        if !seen.insert(path.clone()) {
            return Err(BAD.into());
        }
        books.push(book(&path, name, Some(&media(&data, row)?))?);
    }
    let count = data
        .root("pages")
        .and_then(|v| data.at(&v["pages"]))
        .ok()
        .and_then(Value::as_u64)
        .unwrap_or(1);
    Ok(BookPage {
        books,
        has_next_page: mode == "popular" || u64::from(n) < count,
    })
}

fn gallery(path: &str) -> ResultOf<Table> {
    let data = table(&format!("{path}/__data.json"))?;
    let row = data.at(&Value::from(1))?;
    if path_for(title(&data, row)?)? != path {
        return Err(DENIED.into());
    }
    tags(&data, row)?;
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = gallery(path)?;
    let row = data.at(&Value::from(1))?;
    let tags = tags(&data, row)?;
    let names = |kind: &str| {
        tags.iter()
            .filter(|(k, _)| k == kind)
            .map(|(_, v)| v.clone())
            .collect::<Vec<_>>()
    };
    let authors = names("artist");
    let mut description = vec![];
    for (kind, label) in [
        ("parody", "原著"),
        ("character", "角色"),
        ("group", "製作組"),
    ] {
        let items = names(kind);
        if !items.is_empty() {
            description.push(format!("{label}：{}", items.join("、")));
        }
    }
    description.push(format!(
        "页数：{}",
        data.at(&row["num_pages"])?.as_u64().ok_or(BAD)?
    ));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title(&data, row)?.into(),
        genres: names("tag"),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: Some("Completed".into()),
        description: Some(description.join("\n")),
        cover_url: cover(Some(&media(&data, row)?)),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = gallery(path)?;
    let row = data.at(&Value::from(1))?;
    let mut item = chapter(path, "gallery", title(&data, row)?, None)?;
    item.date_upload = data
        .at(&row["upload_date"])?
        .as_i64()
        .and_then(|v| v.checked_mul(1000));
    Ok(ChapterPage {
        chapters: vec![item],
        has_next_page: false,
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    let data = gallery(path)?;
    let row = data.at(&Value::from(1))?;
    let count = data.at(&row["num_pages"])?.as_u64().ok_or(BAD)?;
    if !(1..=1024).contains(&count) {
        return Err(LIMIT.into());
    }
    let base = media(&data, row)?;
    Ok(Images::Direct(
        (1..=count).map(|n| format!("{base}/pages/{n}")).collect(),
    ))
}
