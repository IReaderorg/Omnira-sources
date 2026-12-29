use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TAG: Select<'static> = Select { id: "tag", label: "分类", options: &[
    ("全部", "全部"),
    ("青春", "青春"),
    ("性感", "性感"),
    ("长腿", "长腿"),
    ("多人", "多人"),
    ("御姐", "御姐"),
    ("巨乳", "巨乳"),
    ("新婚", "新婚"),
    ("媳妇", "媳妇"),
    ("暧昧", "暧昧"),
    ("清纯", "清纯"),
    ("调教", "调教"),
    ("少妇", "少妇"),
    ("风骚", "风骚"),
    ("同居", "同居"),
    ("淫乱", "淫乱"),
    ("好友", "好友"),
    ("女神", "女神"),
    ("诱惑", "诱惑"),
    ("偷情", "偷情"),
    ("出轨", "出轨"),
    ("正妹", "正妹"),
    ("家教", "家教"),
] };
const AREA: Select<'static> = Select { id: "area", label: "地区", options: &[
    ("全部", "-1"),
    ("韩国", "1"),
    ("日本", "2"),
    ("台湾", "3"),
] };
const END: Select<'static> = Select { id: "end", label: "进度", options: &[
    ("全部", "-1"),
    ("连载中", "0"),
    ("已完结", "1"),
] };

pub fn filters() -> Vec<FilterDef> {
    vec![TAG.definition(), AREA.definition(), END.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "book/")
}

fn from_link(q: &str) -> ResultOf<Option<BookPage>> {
    let Some((host, route)) = q.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return Ok(None);
    };
    if !matches!(host.trim_start_matches("www."), "ikanmh.xyz" | "ikanmh.cc" | "jjmhw12.top") {
        return Ok(None);
    }
    let path = if route.starts_with("chapter/") {
        work_path(route, "chapter/")?;
        let doc = document(&format!("{SITE}/{route}"))?;
        href(&doc.select_first("a.view-fix-bottom-bar-item[href^='/book/']")?.ok_or(BAD)?)?
    } else {
        route.to_owned()
    };
    validate(&path)?;
    Ok(Some(one_book(details(&path)?)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let query = !q.is_empty();
    if query && n > 1 {
        return Ok(BookPage { books, has_next_page: false });
    }
    if query && let Some(page) = from_link(q)? {
        return Ok(page);
    }
    let mut url = if mode == "latest" {
        format!("{SITE}/update")
    } else if query {
        format!("{SITE}/search?keyword={}", encode(q))
    } else {
        let params = if mode == "search" { filters } else { &[] };
        let tag = encode(TAG.selected(params)?.unwrap_or("全部"));
        let area = AREA.selected(params)?.unwrap_or("-1");
        let end = END.selected(params)?.unwrap_or("-1");
        format!("{SITE}/booklist/?tag={tag}&area={area}&end={end}")
    };
    if n > 1 {
        let sep = if mode == "latest" { '?' } else { '&' };
        url.push_str(&format!("{sep}page={n}"));
    }
    let doc = document(&url)?;
    let (selector, cover_selector) = if query {
        ("ul.book-list > li", "img.book-list-cover-img")
    } else {
        ("ul.manga-list-2 > li", "img[data-original]")
    };
    for item in doc.select(selector)? {
        let link = if query { None } else { item.select_first(".manga-list-2-title a[href]")? };
        let Some(link) = link.or(item.select_first("a[href]")?) else { continue };
        let title = if query {
            field(&item, "p.book-list-info-title")?
        } else if link.text().is_empty() {
            field(&item, ".manga-list-2-title")?
        } else {
            Some(link.text())
        };
        let Some(title) = title else { continue };
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(&path, &title, attr(&item, cover_selector, "data-original")?.as_deref())?);
    }
    let more = !query && doc.select_first("div.pagination a.paginate-btn[title='下一页']")?.is_some();
    Ok(BookPage { books, has_next_page: more })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select("p.detail-main-info-author")? {
        if row.text().starts_with("作者") {
            author = field(&row, "a")?;
            break;
        }
    }
    Ok(BookDetails {
        key, title: field(&doc, "p.detail-main-info-title")?.ok_or(BAD)?, author,
        cover_url: cover(attr(&doc, ".detail-main-cover img", "data-original")?.as_deref()),
        description: field(&doc, "p.detail-desc")?, status: field(&doc, "span.detail-list-title-1")?,
        genres: doc.select("p.detail-main-info-class a")?.iter().map(Node::text).collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select("ul#detail-list-select a.chapteritem")?.iter().rev() {
            let id = href(a)?;
            work_path(&id, "chapter/")?;
            let label = a.text();
            let number = label.split_once('第').and_then(|(_, s)| {
                s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
            });
            chapters.push(chapter(path, &id, &label, number)?);
        }
    }
    Ok(ChapterPage { chapters, has_next_page: false })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#cp_img img[data-original]", &["data-original"], false)
}
