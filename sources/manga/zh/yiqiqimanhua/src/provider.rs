use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分類",
    options: &[
        ("全部", ""),
        ("中文成人H漫畫", "30"),
        ("日文成人H漫畫", "24"),
        ("全彩CG", "32"),
        ("全彩CG(中文全彩)", "36"),
        ("全彩CG(日文全彩)", "37"),
        ("全彩CG(純圖無字)", "35"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

const CATEGORIES: &[(&str, &str)] = &[
    ("30", "html/category/tt"),
    ("24", "html/category/jj"),
    ("32", "html/category/cg"),
    ("36", "html/category/cg/cg-cn"),
    ("37", "html/category/cg/cg-jp"),
    ("35", "html/category/cg/cg-no"),
];
#[path = "../../../../../templates/mihon_regional/wordpress.rs"]
mod posts;
pub use posts::{chapters, validate};

const LABEL: &str = "Ch. 1";

fn post_id(raw: &str) -> ResultOf<&str> {
    if let Some((_, query)) = raw.split_once('?')
        && let Some(value) = query.split('&').find_map(|s| s.strip_prefix("p="))
    {
        return decimal(value);
    }
    let (path, _) = raw.split_once(".html").ok_or(BAD)?;
    decimal(path.rsplit('/').next().ok_or(BAD)?)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = posts::lookup(q)? {
        return Ok(page);
    }
    let id = if mode == "search" {
        CATEGORY.selected(filters)?.unwrap_or("")
    } else {
        ""
    };
    let mut url = format!("{SITE}/");
    if !id.is_empty() && q.is_empty() {
        let (_, route) = CATEGORIES
            .iter()
            .find(|(value, _)| *value == id)
            .ok_or(BAD)?;
        url.push_str(route);
    }
    if n > 1 {
        url = format!("{}/page/{n}", url.trim_end_matches('/'));
    }
    if !q.is_empty() {
        url.push_str(&format!("?s={}", encode(q)));
        if !id.is_empty() {
            url.push_str(&format!("&cat={id}"));
        }
    } else if id.is_empty() {
        let ids = CATEGORIES.iter().map(|v| v.0).collect::<Vec<_>>().join(",");
        url.push_str(&format!("?cat={}", encode(&ids)));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for article in doc.select("#main article")? {
        let link = article.select_first(".entry-title a")?.ok_or(BAD)?;
        let path = link.attr("href").ok_or(BAD)?;
        let src = attr(&article, ".gp-grid-cover img", "src")?;
        let img = src.as_deref().map(|s| s.strip_prefix("http:").unwrap_or(s));
        books.push(book(post_id(&path)?, &link.text(), img)?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.next.page-numbers")?.is_some(),
    })
}

fn post(id: &str) -> ResultOf<Value> {
    let route = encode(&format!("/wp/v2/posts/{}", decimal(id)?));
    let fields = encode("title,date_gmt,categories,content");
    xhr_json(&format!("{SITE}/?rest_route={route}&_fields={fields}"))
}

fn pages(data: &Value) -> ResultOf<Vec<String>> {
    let doc = Node::parse(required(&data["content"]["rendered"])?)?;
    let mut urls = vec![];
    for img in doc.select("img[src]")? {
        let src = img.attr("src").ok_or(BAD)?;
        urls.push(image(SITE, src.strip_prefix("http:").unwrap_or(&src))?);
    }
    Ok(urls)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = post(path)?;
    let mut genres = vec![];
    for value in array(&data["categories"])? {
        let id = value.as_u64().ok_or(BAD)?.to_string();
        if let Some((name, _)) = CATEGORY.options.iter().find(|(_, v)| *v == id) {
            genres.push(name.to_string());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: Node::parse(required(&data["title"]["rendered"])?)?.text(),
        genres,
        cover_url: cover(pages(&data)?.first().map(String::as_str)),
        status: Some("Completed".into()),
        author: None,
        description: None,
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    Ok(Images::Direct(pages(&post(path)?)?))
}
