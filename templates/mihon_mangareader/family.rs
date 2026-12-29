// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaReader.kt with MangaNow, RawOtaku and Jmanga overrides.
use super::*;
include!("../mihon_mangathemesia/genre_choices.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");

const IMG: &[&str] = &["data-lazy-src","data-src","data-url","src"];

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> { Some(from_link) }

fn from_link(url:&str) -> Reply<BookDetails> {
    if SLUG!="jmanga" {return details(url);}
    let route=path(url)?.trim_end_matches('/').strip_prefix("read/").ok_or(DENIED)?;
    let mut parts=route.split('/');
    let slug=parts.next().filter(|s|!s.is_empty()).ok_or(DENIED)?;
    let suffix=if parts.next().is_some() {"-raw"} else {""};
    details(&format!("{BASE}/read/{slug}{suffix}/"))
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![];
    for (id,options) in OPTIONS {
        if matches!(*id,"genre[]"|"genres") {
            genre_fields(&mut defs,options,id,if LANG=="ja" {"ジャンル"} else {"Genres"},4);
            continue;
        }
        let values: Vec<_> = options.iter().map(|v|v.0).collect();
        defs.push(choice(id,id,&values));
    }
    if LANG=="en" { defs.push(input("sy","Release year")); }
    defs
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut args = vec![];
    let segment = if !q.is_empty() {
        if LANG=="ja" { args.push(format!("q={}",encode(q))); "" }
        else { args.push(format!("keyword={}",encode(q))); "search" }
    } else {
        if listing!="search" {
            args.push(if listing=="latest" { "sort=latest-updated" } else { "sort=most-viewed" }.to_string());
        } else {
            for (id,options) in OPTIONS {
                if matches!(*id,"genre[]"|"genres") {
                    let selected=selected_genres(f,options,id);
                    if *id=="genres" {
                        if !selected.is_empty() {args.push(format!("genres={}",encode(&selected)));}
                    } else {
                        args.extend(selected.split(',').filter(|s|!s.is_empty()).map(|v|format!("genre%5B%5D={}",encode(v))));
                    }
                    continue;
                }
                if let Some((_,value)) = options.iter().find(|v|v.0==field(f,id)) {
                    if !value.is_empty() { args.push(format!("{}={}",encode(id),encode(value))); }
                }
            }
            if SLUG=="jmanga" { args.extend(["status=all".into(),"language=all".into()]); }
            if LANG=="en" && !field(f,"sy").is_empty() { args.push(format!("sy={}",encode(field(f,"sy")))); }
        }
        "filter/"
    };
    args.push(format!("{}={n}",if LANG=="ja" {"p"} else {"page"}));
    let url = format!("{BASE}/{segment}?{}",args.join("&"));
    let doc = document(&url)?;
    let mut books=vec![];
    for a in doc.select(".manga_list-sbs .manga-poster")? {
        let img = first(&a,"img")?;
        books.push(BookItem { key:link(&url,&a.attr("href").ok_or(INVALID)?)?,title:img.attr("alt").ok_or(INVALID)?,
            author:None,cover_url:cover(&url,attr(&img,IMG)) });
    }
    Ok(BookPage {books,has_next_page:doc.select_first("ul.pagination > li.active + li")?.is_some()})
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc=document(key)?;
    let info = first(&doc,"#ani_detail")?;
    let mut author=None;
    let mut status=None;
    for item in info.select(".anisc-info > .item")? {
        match label(&item,".item-head")?.as_deref() {
            Some("Authors:"|"著者:") => {
                let names=labels(&item,"a")?.into_iter().map(|v|v.replace(',',"").trim().to_string())
                    .filter(|v|!v.is_empty()).collect::<Vec<_>>();
                if !names.is_empty() {author=Some(names.join(", "));}
            }
            Some("Status:"|"地位:") => status=label(&item,".name")?,
            _=>(),
        }
    }
    let status=status.and_then(|s| match s.to_lowercase().as_str() {
        "ongoing"|"publishing"|"releasing"=>Some("Ongoing".into()),
        "completed"|"finished"=>Some("Completed".into()),
        "on-hold"|"on_hiatus"=>Some("On hiatus".into()),
        "canceled"|"discontinued"=>Some("Cancelled".into()),
        _=>None,
    });
    let title=first(&info,".manga-name")?.text();
    let mut blocks=label(&info,".description")?.into_iter().collect::<Vec<_>>();
    blocks.extend(label(&info,".manga-name-or")?.filter(|s|s!=&title));
    if SLUG=="jmanga" {
        if let Some(views)=label(&doc,".anisc-info .view")? {blocks.push(views);}
        if let Some(votes)=label(&doc,"[data-name=voted]")?.and_then(|v|v.parse::<u32>().ok()).filter(|v|*v>0)
            && let Some(score)=label(&doc,"[data-name=rating]")?.and_then(|v|v.parse::<f64>().ok()).filter(|v|(0.0..=10.0).contains(v)) {
            blocks.push(format!("{score}/10 ({votes})"));
        }
    }
    Ok(BookDetails { key:key.into(),title,author,status,
        description:(!blocks.is_empty()).then(||blocks.join("\n\n")),genres:labels(&info,".genres > a")?,
        cover_url:cover(key,info.select_first("img")?.and_then(|n|attr(&n,IMG))) })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let selector = if LANG=="ja" { "#ja-chaps > li.chapter-item" } else { "#en-chapters > li.chapter-item" };
    document(key)?.select(selector)?.iter().rev().map(|node| {
        let a=first(node,"a")?;
        let key=link(key,&a.attr("href").ok_or(INVALID)?)?;
        let mut row=chapter(key,label(&a,".name")?.unwrap_or_else(||a.text()))?;
        if let Some(id)=node.attr("data-id").filter(|s|!s.trim().is_empty()) {
            row.reader=Some(IndexedReader {id,pages:reader_images});
        }
        Ok(row)
    }).collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    // Keep the durable chapter link; resolve the reader's current ID at selection.
    let id = first(&document(key)?,"div[data-reading-id]")?.attr("data-reading-id").ok_or(INVALID)?;
    reader_images(key,&id)
}

fn reader_images(key:&str,id:&str) -> Reply<Vec<String>> {
    if id.is_empty() || id.len()>128 || !id.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'_'|b'-')) { return Err(INVALID.into()); }
    let api = if LANG=="ja" { format!("{BASE}/json/chapter?mode=vertical&id={id}") }
        else { format!("{BASE}/ajax/image/list/{id}?mode=vertical") };
    let mut req=HostHttpRequest::get(api);
    req.headers.insert("accept".into(),"application/json, text/javascript, */*; q=0.01".into());
    req.headers.insert("x-requested-with".into(),"XMLHttpRequest".into());
    let data: serde_json::Value=serde_json::from_str(&response(http::request(&req)?)?).map_err(|_|INVALID)?;
    let doc=Node::parse(data["html"].as_str().ok_or(INVALID)?)?;
    let selector=if SLUG=="manganow" { ".container-reader-chapter > .iv-card:not([data-url$='manganow.jpg'])" }
        else { ".container-reader-chapter > div > img" };
    doc.select(selector)?.iter().map(|node| {
        let url=attr(node,IMG).or(node.select_first("img")?.and_then(|n|attr(&n,IMG))).ok_or(INVALID)?;
        absolute(key,&url)
    }).collect()
}
