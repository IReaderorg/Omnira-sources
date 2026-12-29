// SPDX-License-Identifier: Apache-2.0
// Keiyoushi Manga18.kt and Filters.kt. All registrations are mature.
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use base64::Engine;

pub fn filters() -> Vec<FilterDef> {
    if SLUG == "hanman18" { return vec![]; }
    vec![input("tag","Tag slug (without a search term)"),choice("sort","Tag sort",&["Latest","Views","A-Z"])]
}

pub fn browse(listing: &str, query: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let tag = field(f,"tag");
    let url = match listing {
        "popular" => format!("{BASE}/list-manga/{n}?order_by=views"),
        "latest" => format!("{BASE}/list-manga/{n}"),
        _ if query.is_empty() && !tag.is_empty() && SLUG != "hanman18" => {
            let sort = match field(f,"sort") { "Views"=>"?order_by=views","A-Z"=>"?order_by=name",_=>"" };
            format!("{BASE}/manga-list/{}/{n}{sort}",encode(tag))
        }
        _ => format!("{BASE}/list-manga/{n}?search={}",encode(query)),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for node in doc.select("div.story_item")? {
        let href = first(&node,"a")?.attr("href").ok_or(INVALID)?;
        books.push(BookItem { key:link(&url,&href)?,title:first(&node,"div.mg_info > div.mg_name a")?.text(),
            author:None,cover_url:cover(&url,node.select_first("img")?.and_then(|n|n.attr("src"))) });
    }
    Ok(BookPage { books,has_next_page:doc.select_first(".pagination > li:last-child:not(.active)")?.is_some() })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let info = first(&doc,"div.detail_listInfo")?;
    let mut author = None;
    let mut status = None;
    for node in info.select("div.item")? {
        let name = label(&node,"div.info_label")?.unwrap_or_default().to_lowercase();
        let value = label(&node,"div.info_value")?.filter(|v|v != "Updating");
        if name.contains("author") || name.contains("autor") { author = value; }
        else if name.contains("status") { status = value; }
    }
    Ok(BookDetails { key:key.into(),title:first(&doc,"div.detail_name > h1")?.text(),author,status,
        genres:labels(&info,"div.info_value > a[href*='/manga-list/']")?,
        description:label(&doc,"div.detail_reviewContent")?,
        cover_url:cover(key,doc.select_first("div.detail_avatar > img")?.and_then(|n|n.attr("src"))) })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterItem>> {
    document(key)?.select("div.chapter_box .item")?.iter().rev().map(|node| {
        let a = first(node,"a")?;
        let mut c = chapter(link(key,&a.attr("href").ok_or(INVALID)?)?,a.text())?;
        c.date_upload = label(node,"p")?.and_then(|s|utilities::date(&s).ok());
        Ok(c)
    }).collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let body = get(key)?;
    let data = body.split_once("slides_p_path").and_then(|(_,s)|s.split_once('['))
        .and_then(|(_,s)|s.split_once(']')).ok_or(INVALID)?.0;
    data.trim().trim_end_matches(',').split(',').map(|s| {
        let bytes = base64::engine::general_purpose::STANDARD.decode(s.trim().trim_matches('"')).map_err(|_|INVALID)?;
        absolute(key,std::str::from_utf8(&bytes).map_err(|_|INVALID)?)
    }).collect()
}
