// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaWork.kt and Filters.kt, with each provider's options.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/genre_choices.rs");

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> { None }

pub fn filters() -> Vec<FilterDef> {
    let mut defs=vec![];
    for &(id,label,options) in OPTIONS {
        if id.ends_with("[]") {
            genre_fields(&mut defs,options,id,label,4);
        } else {
            let values: Vec<_> = options.iter().map(|p|p.0).collect();
            defs.push(choice(id,label,&values));
        }
    }
    defs
}

const IMG: &[&str] = &["src","data-src","data-lazy-src"];

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut url = format!("{BASE}/{DIRECTORY}/");
    if n>1 { url.push_str(&format!("page/{n}/")); }
    url.push_str(&format!("?title={}",encode(q)));
    for (id,_,values) in OPTIONS {
        if id.ends_with("[]") {
            for item in selected_genres(f,values,id).split(',').filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{}={}",encode(id),encode(item)));
            }
            continue;
        }
        let value = match (*id,listing) {
            ("order","popular") => "popular",
            ("order","latest") => "update",
            _ => values.iter().find(|v|v.0==field(f,id)).map(|p|p.1).unwrap_or(if *id=="order" { "title" } else { "" }),
        };
        url.push_str(&format!("&{}={}",encode(id),encode(value)));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div.w-full.h-full")? {
        let Some(a) = card.select_first("a[href*='/manga/']")? else { continue };
        let title = attr(&a,&["title"]).or(label(&card,"h1")?).ok_or(INVALID)?;
        books.push(BookItem { key:link(&url,&a.attr("href").ok_or(INVALID)?)?, title, author:None,
            cover_url:cover(&url,a.select_first("img")?.and_then(|n|attr(&n,IMG))) });
    }
    Ok(BookPage { books,has_next_page:doc.select_first(".pagination .page-numbers.current + a[href]")?.is_some() })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let mut author = None;
    for node in doc.select("div.grid.grid-cols-2.gap-4.text-sm.text-gray-600.mb-6 > div")? {
        if label(&node,"strong")?.as_deref()==Some("Autor(es)") { author=label(&node,"p")?; break; }
    }
    let status=doc.select("*:has(+ [itemprop=genre])")?.iter().map(|v| v.text()).find(|s| {
        matches!(s.trim().to_lowercase().as_str(), "publishing"|"ongoing"|"em andamento"|
            "finished"|"completed"|"concluído"|"concluido"|"finalizado"|"on hold"|"on-hold"|
            "hiatus"|"em hiato"|"cancelled"|"canceled"|"cancelado")
    });
    Ok(BookDetails { key:key.into(),author,status,title:first(&doc,"h1.text-4xl.font-bold.mb-2")?.text(),
        genres:labels(&doc,"[itemprop=genre]")?,
        description:label(&doc,"div.text-base.leading-relaxed.mb-6.text-muted-foreground")?,
        cover_url:cover(key,doc.select_first("img[itemprop=image], [itemprop=image] img")?.and_then(|n|attr(&n,IMG))) })
}

fn load(id: u64, count: u32, page: u32, order: &str) -> Reply<Node> {
    if !matches!(order,"DESC"|"ASC") || count>1000 { return Err(INVALID.into()); }
    let mut payload = String::new();
    for (name,value) in [("action","load_chapters".into()),("post_id",id.to_string()),("count",count.to_string()),
        ("paged",page.to_string()),("order",order.into())] {
        payload.push_str(&format!("--OmniraForm\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"));
    }
    payload.push_str("--OmniraForm--\r\n");
    let mut req = HostHttpRequest::post(format!("{BASE}/wp-admin/admin-ajax.php"),payload);
    req.headers.insert("content-type".into(),"multipart/form-data; boundary=OmniraForm".into());
    Node::parse(&response(http::request(&req)?)?)
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let mut doc = document(key)?;
    let container = first(&doc,"#chapter_list.chapter_list_container")?;
    let post = container.attr("data-post-id").and_then(|s|s.parse().ok());
    let count = container.attr("data-count").and_then(|s|s.parse().ok()).unwrap_or(1000);
    let mut rows = vec![];
    let mut current = 1;
    for step in 0..8 {
        for node in doc.select("#chapter_list.chapter_list_container li")? {
            let a = first(&node,"a[href]")?;
            let title = first(&node,"span.m-0, span.line-clamp-1")?.text();
            let mut row = chapter(link(key,&a.attr("href").ok_or(INVALID)?)?,title)?;
            row.number = row.title.split(|c:char|!c.is_ascii_digit() && c!='.' && c!=',')
                .find_map(|v|v.replace(',',".").parse().ok());
            row.date_upload = labels(&node,"span")?.last().and_then(|v|upload_date(v,None,true));
            rows.push(row);
        }
        let next = doc.select("button.load-chapters[data-paged]")?.into_iter().find_map(|n| {
            let page = n.attr("data-paged")?.parse::<u32>().ok()?;
            (page>current).then_some((page,n.attr("data-order").unwrap_or_else(||"DESC".into())))
        });
        let Some((page,order))=next else { break };
        if step==7 { return Err(LIMIT.into()); }
        doc=load(post.ok_or(INVALID)?,count,page,&order)?;
        current=page;
    }
    rows.reverse();
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let html = get(key)?;
    let urls = images(&Node::parse(&html)?,key,"div.reader-area img#imagech, div.reader-area img[src*='/manga_auto_capitulos/']",IMG)?;
    if !urls.is_empty() { return Ok(urls); }
    html.split("\"image\"").skip(1).filter_map(|s|s.trim_start().strip_prefix(':'))
        .filter_map(|s|serde_json::Deserializer::from_str(s).into_iter::<String>().next())
        .map(|v|absolute(key,&v.map_err(|_|INVALID)?)).collect()
}
