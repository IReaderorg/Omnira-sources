use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分类",
    options: &[
        ("全部", "0"),
        ("插画精选", "7"),
        ("P站画师", "3"),
        ("P站美图", "2"),
        ("图集画册", "8"),
        ("动漫壁纸", "5"),
        ("电脑壁纸", "6"),
        ("插画", "4"),
        ("COSPLAY", "12"),
        ("动漫快讯", "9"),
        ("动漫下载", "617"),
        ("周边", "387"),
        ("未分类", "1"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("发布时间", "date"),
        ("评论最多", "comment_count"),
        ("浏览数量", "views"),
        ("点赞最多", "zan"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition(), SORT.definition()]
}

#[path = "../../../../../templates/mihon_regional/wordpress.rs"]
mod posts;
pub use posts::{chapters, validate};

const LABEL: &str = "Gallery";

fn post_id(raw: &str) -> ResultOf<&str> {
    decimal(raw.split('/').next().ok_or(BAD)?)
}

fn cards(doc: &Node, has_next_page: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    for item in doc.select(".kzpost-data")? {
        let Some(title) = field(&item, ".posr-tit")? else {
            continue;
        };
        let path = href(&item.select_first("a")?.ok_or(BAD)?)?;
        books.push(book(
            post_id(&path)?,
            &title,
            attr(&item, "img.cardImage", "data-original")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = posts::lookup(q)? {
        return Ok(page);
    }
    let category = if mode == "search" {
        CATEGORY.selected(filters)?.unwrap_or("0")
    } else {
        "0"
    };
    if !q.is_empty() {
        let path = if n > 1 {
            format!("page/{n}")
        } else {
            String::new()
        };
        let mut url = format!("{SITE}/{path}?s={}", encode(q));
        if category != "0" {
            url.push_str(&format!("&cat={category}"));
        }
        let doc = document(&url)?;
        return cards(&doc, doc.select_first("a.next.page-numbers")?.is_some());
    }
    let order = match mode {
        "popular" => "views",
        "latest" => "date",
        _ => SORT.selected(filters)?.unwrap_or("date"),
    };
    let body = format!(
        "action=postlist_newajax&type=sxpost&cat={category}&term=category&paged={n}&orderby={order}"
    );
    let response = form_query(&format!("{SITE}/wp-admin/admin-ajax.php"), &body)?;
    let data = &response["data"];
    let Some(raw) = data["html"].as_str() else {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    };
    cards(&Node::parse(raw)?, data["starus"] == 1)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let content = doc.select_first("#content .content_left")?.ok_or(BAD)?;
    let mut genres = vec![];
    for link in doc.select(".kz-post_tags_list a")? {
        let name = link.text();
        if !genres.contains(&name) {
            genres.push(name);
        }
    }
    let mut text = vec![];
    for block in content.select("p, h2")? {
        if block
            .attr("class")
            .is_some_and(|s| s.split_whitespace().any(|name| name == "kj"))
        {
            break;
        }
        if block
            .select_first("img, a, .guest_down, .kz-dtpost-div")?
            .is_none()
            && !block.text().is_empty()
        {
            text.push(block.text());
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".kz-single-data h1")?.ok_or(BAD)?,
        author: None,
        cover_url: cover(attr(&content, "img", "src")?.as_deref()),
        genres,
        status: Some("Completed".into()),
        description: (!text.is_empty()).then(|| text.join("\n\n")),
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{path}");
    let first = document(&url)?;
    let total = first
        .select(".page_imges a.page-numbers")?
        .iter()
        .filter_map(|a| a.text().parse::<u32>().ok())
        .max()
        .unwrap_or(1);
    if !(1..=8).contains(&total) {
        return Err(LIMIT.into());
    }
    let mut urls = vec![];
    for n in 1..=total {
        let rest;
        let doc = if n == 1 {
            &first
        } else {
            rest = document(&format!("{url}/{n}"))?;
            &rest
        };
        for img in doc.select("#content .content_left img")? {
            urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
        }
    }
    Ok(Images::Direct(urls))
}
