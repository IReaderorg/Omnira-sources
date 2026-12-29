use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("人气", "click"), ("更新", "date"), ("收藏", "shoucang")],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分类",
    options: &[
        ("全部", ""),
        ("热血", "rexue"),
        ("冒险", "maoxian"),
        ("搞笑", "gaoxiao"),
        ("战争", "zhanzhen"),
        ("神魔", "shenmo"),
        ("悬疑", "xuanyi"),
        ("社会", "shehui"),
        ("恋爱", "lianai"),
        ("吸血", "xixue"),
        ("萝莉", "luoli"),
        ("霸总", "bazong"),
        ("玄幻", "xuanhuan"),
        ("古风", "gufeng"),
        ("历史", "lishi"),
        ("漫改", "mangai"),
        ("游戏", "youxi"),
        ("穿越", "chuanyue"),
        ("科幻", "kehuan"),
        ("都市", "dushi"),
        ("武侠", "wuxia"),
        ("修真", "xiuzhen"),
        ("生活", "shenghuo"),
        ("动作", "dongzuo"),
        ("精品", "jingpin"),
        ("连载", "lianzai"),
        ("完结", "wanjie"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), CATEGORY.definition()]
}

#[path = "../../../../../templates/mihon_regional/chinese_serial.rs"]
mod serial;
pub use serial::validate;

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = serial::direct(q, "kanman.com")? {
        return Ok(page);
    }
    let sort = match mode {
        "latest" => "date",
        "popular" => "click",
        _ => SORT.selected(filters)?.unwrap_or("click"),
    };
    let category = if mode == "search" && q.is_empty() {
        CATEGORY.selected(filters)?.unwrap_or("")
    } else {
        ""
    };
    let mut prefix = format!(
        "{SITE}/api/getsortlist/?orderby={sort}&search_key={}",
        encode(q)
    );
    if !category.is_empty() {
        prefix.push_str(&format!("&comic_sort={category}"));
    }
    let full = q.is_empty() && category.is_empty();
    let (start, last) = if full {
        let doc = document(&format!("{SITE}/sort/all.html"))?;
        let last = doc
            .select("div.J_pages a")?
            .iter()
            .filter_map(|a| a.text().parse::<u32>().ok())
            .max()
            .unwrap_or(1);
        ((n - 1) * 4 + 1, last)
    } else {
        ((n - 1) * 4 + 1, u32::MAX)
    };
    let end = (start + 3).min(last);
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut has_next_page = end < last;
    for page in start..=end {
        let data = xhr_json(&format!("{prefix}&page={page}&size=48"))?;
        let rows = array(&data["data"]["data"])?;
        if rows.is_empty() && !full {
            has_next_page = false;
            break;
        }
        for row in rows {
            let id = row["comic_id"].as_u64().ok_or(BAD)?.to_string();
            if seen.insert(id.clone()) {
                let mut item = book(&id, required(&row["comic_name"])?, None)?;
                item.cover_url = serial::thumbnail(row["cover_img"].as_str());
                books.push(item);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = serial::series(path)?;
    let meta = |property: &str| attr(&doc, &format!("meta[property='og:{property}']"), "content");
    let tags = meta("novel:category")?.unwrap_or_default();
    let mut info = vec![];
    info.extend(field(&doc, "div.mhjj .desc-box .content")?);
    info.extend(field(&doc, "div.mhjj .update-date")?);
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "div.description h1.title")?.ok_or(BAD)?,
        author: meta("novel:author")?,
        cover_url: serial::thumbnail(meta("image")?.as_deref()),
        genres: tags
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        status: meta("novel:status")?,
        description: (!info.is_empty()).then(|| info.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = serial::series(path)?;
        for item in doc
            .select("#j_chapter_list > li.item:not(.lock)")?
            .iter()
            .rev()
        {
            let link = href(&item.select_first("a")?.ok_or(BAD)?)?;
            let file = link.strip_prefix(&format!("{path}/")).ok_or(DENIED)?;
            let id = file.strip_suffix(".html").unwrap_or(file);
            work_path(id, "")?;
            chapters.push(chapter(
                path,
                id,
                &field(item, "p.name")?.ok_or(BAD)?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!(
        "{SITE}/api/getchapterinfov2?comic_id={path}&chapter_newid={}",
        encode(id)
    ))?;
    let mut urls = vec![];
    for src in array(&data["data"]["current_chapter"]["chapter_img_list"])? {
        urls.push(image(SITE, required(src)?)?);
    }
    Ok(Images::Direct(urls))
}
