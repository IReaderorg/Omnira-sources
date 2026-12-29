use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "题材",
    options: &[
        ("全部", "0"),
        ("恋爱", "20"),
        ("古风", "46"),
        ("穿越", "80"),
        ("大女主", "77"),
        ("青春", "47"),
        ("非人类", "92"),
        ("奇幻", "22"),
        ("都市", "48"),
        ("总裁", "52"),
        ("强剧情", "82"),
        ("玄幻", "63"),
        ("系统", "86"),
        ("悬疑", "65"),
        ("末世", "91"),
        ("热血", "67"),
        ("萌系", "62"),
        ("搞笑", "71"),
        ("重生", "89"),
        ("异能", "68"),
        ("冒险", "93"),
        ("武侠", "85"),
        ("竞技", "72"),
        ("正能量", "54"),
    ],
};
const REGION: Select<'static> = Select {
    id: "region",
    label: "区域",
    options: &[("全部", "1"), ("国漫", "2"), ("韩漫", "3"), ("日漫", "4")],
};
const PAYS: Select<'static> = Select {
    id: "pays",
    label: "属性",
    options: &[
        ("全部", "0"),
        ("免费", "1"),
        ("付费", "2"),
        ("VIP抢先看", "3"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "进度",
    options: &[("全部", "0"), ("连载中", "1"), ("已完结", "2")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("推荐", "1"), ("最火热", "2"), ("新上架", "3")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        GENRE.definition(),
        REGION.definition(),
        PAYS.definition(),
        STATUS.definition(),
        SORT.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("web/topic/").ok_or(DENIED)?).map(|_| ())
}

fn results(rows: &Value, more: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    if !rows.is_null() {
        for row in array(rows)? {
            let path = format!("web/topic/{}", row["id"].as_u64().ok_or(BAD)?);
            validate(&path)?;
            books.push(book(
                &path,
                required(&row["title"])?,
                row["vertical_image_url"].as_str(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/web/topic/"))
        .or_else(|| q.strip_prefix("https://m.kuaikanmanhua.com/mobile/"))
    {
        let path = format!(
            "web/topic/{}",
            decimal(raw.split(['/', '?', '#']).next().ok_or(DENIED)?)?
        );
        return Ok(one_book(details(&path)?));
    }
    if !q.is_empty() {
        let data = xhr_json(&format!(
            "https://api.kkmh.com/v1/search/topic?q={}&since={}&size=10",
            encode(q),
            (n - 1) * 10
        ))?;
        return results(
            &data["data"]["hit"],
            data["data"]["since"].as_i64().is_some_and(|v| v >= 0),
        );
    }
    let sort = match mode {
        "popular" => "2",
        "latest" => "3",
        _ => SORT.selected(filters)?.unwrap_or("1"),
    };
    let genre = GENRE.selected(filters)?.unwrap_or("0");
    let region = REGION.selected(filters)?.unwrap_or("1");
    let pays = PAYS.selected(filters)?.unwrap_or("0");
    let state = STATUS.selected(filters)?.unwrap_or("0");
    let doc = document(&format!(
        "{SITE}/tag/{genre}?region={region}&pays={pays}&state={state}&sort={sort}&page={n}"
    ))?;
    let more = attr(&doc, "ul.pagination li:nth-last-child(2) a", "class")?
        .is_some_and(|s| !s.contains("active"));
    results(&crate::nuxt::first(&doc)?["dataList"], more)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let data = crate::nuxt::first(&document(&key)?)?;
    let topic = &data["topicInfo"];
    Ok(BookDetails {
        key,
        title: required(&topic["title"])?.into(),
        author: topic["user"]["nickname"].as_str().map(str::to_string),
        cover_url: cover(topic["vertical_image_url"].as_str()),
        genres: vec![],
        description: topic["description"].as_str().map(str::to_string),
        status: topic["update_status"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = crate::nuxt::first(&document(&format!("{SITE}/{path}"))?)?;
    let mut chapters = vec![];
    for comic in array(&data["comicList"])?.iter().rev() {
        let id = format!("web/comic/{}", comic["id"].as_u64().ok_or(BAD)?);
        let mut item = chapter(path, &id, required(&comic["title"])?, None)?;
        item.date_upload = comic["created_at"].as_i64();
        chapters.push(item);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let number = decimal(id.strip_prefix("web/comic/").ok_or(DENIED)?)?;
    let data = crate::nuxt::first(&document(&format!("{SITE}/webs/comic-next/{number}"))?)?;
    let rows = &data["res"]["data"]["comic_info"]["comic_images"];
    if !rows.is_array() || array(rows)?.is_empty() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for row in array(rows)? {
        let src = row["url1280"].as_str().or(row["url"].as_str()).ok_or(BAD)?;
        urls.push(image(SITE, src)?);
    }
    Ok(Images::Direct(urls))
}
