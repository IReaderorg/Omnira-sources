// SPDX-License-Identifier: Apache-2.0
// Keiyoushi FMReader.kt; only public documents and standard host sessions.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
include!("genres.rs");
include!("../mihon_mangathemesia/genre_choices.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use base64::Engine;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> { Some(details) }

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![input("author","Author"),input("group","Group"),choice("m_status","Status",&["All","Ongoing","Completed"]),
        choice("sort","Order",&["views","name","last_update"]),FilterDef::Toggle{id:"asc".into(),label:"Ascending".into(),default:false}];
    genre_fields(&mut defs, GENRES, "genre", "Include genre", 4);
    genre_fields(&mut defs, GENRES, "ungenre", "Exclude genre", 4);
    defs
}

fn route(listing:&str,q:&str,n:u32,f:&[FilterValue]) -> String {
    let base=format!("{BASE}/manga-list.html");
    if listing=="search" {
        let mut url=format!("{base}?name={}&page={n}",encode(q));
        for param in ["author","group","m_status","genre","ungenre","sort"] {
            let selection;
            let mut value=if matches!(param,"genre"|"ungenre") {
                selection=selected_genres(f,GENRES,param);
                selection.as_str()
            } else {field(f,param)};
            if param=="m_status" {value=match value {"Ongoing"=>"1","Completed"=>"2",_=>""};}
            if !value.is_empty() {url.push_str(&format!("&{param}={}",encode(value)));}
        }
        if field(f,"asc")=="true" {url.push_str("&sort_type=ASC");}
        return url;
    }
    if listing=="latest" && SLUG=="welovemangaone" {return format!("{base}?page={n}&sort=last_update");}
    let sort=if listing=="popular" {"views"} else {"last_update"};
    let fields=if SLUG=="nihonkuni" {"artist=&author=&group=&m_status=&name=&genre=&ungenre=&magazine=&"} else {""};
    format!("{base}?listType=pagination&page={n}&{fields}sort={sort}&sort_type=DESC")
}

fn photo(node:&Node) -> Option<String> {
    attr(node,&["data-original","data-src","data-bg","data-srcset"])
        .or_else(||node.attr("style").and_then(|s|Some(s.split_once('(')?.1.split_once(')')?.0.trim_matches(['\'','"']).to_owned())))
        .or_else(||node.attr("src"))
}

fn decode(s:&str) -> Reply<String> {
    let bytes=base64::engine::general_purpose::STANDARD.decode(s.trim()).map_err(|_|INVALID)?;
    String::from_utf8(bytes).map_err(|_|INVALID.into())
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue]) -> Reply<BookPage> {
    let url=route(listing,q,n,f);
    let doc=document(&url)?;
    let special=SLUG=="nihonkuni";
    let mut books=vec![];
    for row in doc.select(if special {"div.manga-grid div.manga-card"} else {"div.media, .thumb-item-flow"})? {
        let anchor=first(&row,if special {".manga-title"} else {"h3 a, .series-title a"})?;
        let selector=match SLUG {"rawlh"=>"div.content.img-in-ratio","nihonkuni"=>".manga-cover",_=>"img, .thumb-wrapper .img-in-ratio"};
        books.push(BookItem {key:link(&url,&anchor.attr("href").ok_or(INVALID)?)?,title:anchor.text(),author:None,
            cover_url:cover(&url,row.select_first(selector)?.as_ref().and_then(photo))});
    }
    let next=if special {doc.select_first(".page-link.next[href]")?.is_some()} else {
        doc.select_first("div.col-lg-9 button.btn-info")?.is_some() || labels(&doc,".pagination a:not(.disabled)")?.iter().any(|v|v.contains('»'))
    };
    Ok(BookPage {books,has_next_page:next})
}

pub fn details(key:&str) -> Reply<BookDetails> {
    let doc=document(key)?;
    let special=SLUG=="nihonkuni";
    let title=if special {
        match label(&doc,".breadcrumb-item.active")? {
            Some(s)=>s,None=>decode(&first(&doc,"h1.manga-main-title")?.attr("data-enc").ok_or(INVALID)?)?,
        }
    } else {first(&doc,".manga-info h1, .manga-info h3")?.text()};
    let info=first(&doc,match SLUG {"nihonkuni"=>"div.manga-detail-container","rawinu"=>"div.card-body div.row",_=>"div.row"})?;
    let poster=if special {"img.manga-cover-image"} else {"img.thumbnail"};
    let summary=if special {".description-text-content"} else {"div.detail .content, div.row ~ div.row:has(h3:first-child) p, .summary-content p"};
    Ok(BookDetails {key:key.into(),title,author:label(&info,"li a.btn-info")?,status:label(&info,"li a.btn-success")?,
        genres:labels(&info,if special {"li:has(.fa-tags) a.btn-danger"} else {"li a.btn-danger"})?,
        description:label(&doc,summary)?,cover_url:cover(key,info.select_first(poster)?.as_ref().and_then(photo))})
}

pub fn chapters(key:&str) -> Reply<Vec<ChapterRow>> {
    let api=format!("{BASE}/app/manga/controllers/cont.Listchapter.php");
    let (doc,reference)=match SLUG {
        "rawinu"=>{
            let slug=path(key)?.strip_prefix("manga-").and_then(|s|s.strip_suffix(".html")).ok_or(INVALID)?;
            dated_document(&format!("{api}?slug={}",encode(slug)))?
        }
        "welovemangaone"=>{
            let mid=path(key)?.split('/').find(|s|!s.is_empty() && s.bytes().all(|b|b.is_ascii_digit())).ok_or(INVALID)?;
            dated_document(&format!("{api}?mid={mid}"))?
        }
        _=>dated_document(key)?,
    };
    let selector=if SLUG=="nihonkuni" {"#chapters_raw_data > a"} else {"div#list-chapters p, table.table tr, .list-chapters > a"};
    let mut rows=vec![];
    for row in doc.select(selector)?.into_iter().rev() {
        let anchor=row.select_first("a")?;
        let a=anchor.as_ref().unwrap_or(&row);
        let Some(href)=a.attr("href") else {continue};
        let title=if SLUG=="nihonkuni" {first(&row,".chapter-name")?.text()} else {attr(a,&["title"]).unwrap_or_else(||a.text())};
        let mut c=chapter(link(key,&href)?,title)?;
        c.date_upload=row.attr("data-time").or(label(&row,"time, .chapter-time, .publishedDate")?).and_then(|s|upload_date(&s,reference.as_deref(),true));
        rows.push(c);
    }
    Ok(rows)
}

pub fn pages(key:&str) -> Reply<Vec<String>> {
    let mut doc=document(key)?;
    if SLUG=="nihonkuni" {
        return doc.select("img[id^=page]")?.iter().filter(|n|n.attr("id").is_some_and(|v|v[4..].parse::<u32>().is_ok()))
            .map(|n|absolute(key,&n.attr("src").ok_or(INVALID)?)).collect();
    }
    if matches!(SLUG,"rawinu"|"welovemangaone") {
        let id=first(&doc,"#chapter")?.attr("value").ok_or(INVALID)?;
        let script=if SLUG=="rawinu" {"cont.imagesChap.php"} else {"cont.listImg.php"};
        doc=document(&format!("{BASE}/app/manga/controllers/{script}?cid={}",encode(&id)))?;
    }
    doc.select("img.chapter-img")?.iter().map(|img| {
        let url=if SLUG=="rawlh" {
            let data=attr(img,&["data-img","data-original","data-src","data-srcset","data-aload","src"]).ok_or(INVALID)?;
            if data.contains('.') {data} else {decode(&data)?}
        } else {photo(img).ok_or(INVALID)?};
        absolute(key,&url)
    }).collect()
}
