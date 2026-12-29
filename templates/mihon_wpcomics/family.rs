// SPDX-License-Identifier: Apache-2.0
// Adapted from WPComics.kt, Dto.kt and the registered site overrides.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
include!("genres.rs");
include!("../mihon_mangathemesia/catalog_filters.rs");
include!("../mihon_mangathemesia/genre_choices.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use serde_json::Value;

const ATTRS:&[&str]=&["data-original","data-src","src"];
fn regional() -> bool { matches!(SLUG,"doctruyen3q"|"toptruyen") }

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> { if matches!(SLUG,"xoxocomics"|"toptruyen"|"doctruyen3q") {None} else {Some(from_link)} }

pub fn filters() -> Vec<FilterDef> {
    if SLUG=="nettruyens" {
        let mut defs = vec![
            choice("status","Status",&["All","completed","on-going","on-hold","canceled"]),
            choice("sex","Audience",&["All","Boy","Girl"]),input("chapter_count","Minimum chapters"),
            choice("sort","Order",&["latest-updated","views","views_month","views_week","views_day","score","az","za","chapters","new","old"])];
        genre_fields(&mut defs, NET, "genres", "Include genre", 4);
        genre_fields(&mut defs, NET, "notGenres", "Exclude genre", 4);
        return defs;
    }
    let mut defs = if SLUG == "toptruyen" {
        let mut rows = vec![];
        genre_fields(&mut rows, TOP, "genre", "Genre", 1);
        rows
    } else { catalog_fields("genre", "Genre name", 1) };
    if SLUG!="raw18" { defs.push(choice("status","Status",&["All","Ongoing","Completed"])); }
    if !regional() && SLUG!="xoxocomics" {
        let labels:Vec<_>=SORT.iter().map(|v|v.0).collect();
        defs.push(choice("sort","Order",&labels));
    }
    if SLUG=="nettruyenviet" {
        let mut tags=vec!["All"];
        tags.extend(TAGS);
        defs.push(choice("tag","Website",&tags));
    }
    defs
}

fn categories(doc: &Node) -> Reply<Catalog> {
    let mut entries = Vec::new();
    if SLUG == "luottruyen" {
        for item in doc.select("input[name=categories]")?.into_iter().take(128) {
            let (Some(id),Some(value)) = (item.attr("id"),item.attr("value")) else { continue };
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'))
                && let Some(name) = label(doc,&format!("label[for='{id}']"))? {
                entries.push((name,value));
            }
        }
        return Ok(entries);
    }
    let selector = match SLUG {
        "xoxocomics" => ".genres h2 + ul.nav li a",
        "doctruyen3q" | "toptruyen" => ".categories-detail ul.nav li:not(.active) a",
        _ => ".genres ul.nav li:not(.active) a",
    };
    let delimiter = if SLUG=="raw18" { '=' } else { '/' };
    for item in doc.select(selector)?.into_iter().take(128) {
        if let Some(href) = item.attr("href")
            && let Some((_, value)) = href.trim_end_matches('/').rsplit_once(delimiter)
            && !value.contains(['?','#','&']) {
            entries.push((item.text().trim().into(),value.into()));
        }
    }
    Ok(entries)
}

fn route(listing:&str,q:&str,n:u32,f:&[FilterValue],genre:&str) -> String {
    let suffix=if n>1 {format!("?page={n}")} else {String::new()};
    if SLUG=="nettruyens" {
        let tail=if n>1 {format!("/{n}")} else {String::new()};
        match listing {
            "popular"=>return format!("{BASE}/tim-kiem-nang-cao{tail}?sort=views"),
            "latest"=>return format!("{BASE}/danh-sach-truyen{tail}"),
            _ if !q.is_empty()=>return format!("{BASE}/search{tail}?keyword={}",encode(q)),
            _=>(),
        }
        let args=["genres","notGenres","status","sex","chapter_count","sort"].iter().filter_map(|id| {
            let picked;
            let val = if matches!(*id,"genres"|"notGenres") {
                picked=selected_genres(f,NET,id);
                picked.as_str()
            } else { field(f,id) };
            (!matches!(val,""|"All")).then(||format!("{id}={}",encode(val)))
        }).collect::<Vec<_>>().join("&");
        let mut url=format!("{BASE}/tim-kiem-nang-cao{tail}");
        if !args.is_empty() {url.push('?');url.push_str(&args);}
        return url;
    }
    match (listing,SLUG) {
        ("popular","luottruyen")=>return format!("{BASE}/tim-truyen?status=-1&sort=10&page={n}"),
        ("latest","luottruyen")=>return format!("{BASE}/tim-truyen-nang-cao?status=-1&sort=0&advancedSearch=true&page={n}"),
        ("popular","nettruyenviet")=>return format!("{BASE}/{SEARCH}?sort=10&page={n}"),
        ("latest","nettruyenviet")=>return format!("{BASE}/truyen-tranh-moi?page={n}"),
        ("latest","xoxocomics")=>return format!("{BASE}/comic-update?page={n}"),
        ("popular",_)=>return format!("{BASE}/{POPULAR}{suffix}"),
        ("latest",_)=>return format!("{BASE}/{suffix}"),
        _=>(),
    }
    let mut url=format!("{BASE}/{SEARCH}");
    let mut args=vec![];
    let status=match field(f,"status") { "Ongoing"=>"1","Completed"=>"2",_=>"" };
    let sort=SORT.iter().find(|v|v.0==field(f,"sort")).map_or("",|v|v.1);
    if !q.is_empty() && matches!(SLUG,"xoxocomics"|"nettruyenviet") {
        return format!("{url}?keyword={}&page={n}",encode(q));
    }
    if SLUG=="nettruyenviet" && TAGS.contains(&field(f,"tag")) { return format!("{BASE}{}?page={n}",field(f,"tag")); }
    if SLUG=="xoxocomics" {url=format!("{BASE}/");}
    if !genre.is_empty() {
        match SLUG {
            "raw18"=>args.push(format!("genre={}",encode(genre))),
            "luottruyen"=>args.push(format!("categories={}&includeCategories=true",encode(genre))),
            _=>url=format!("{}/{}",url.trim_end_matches('/'),encode(genre)),
        }
    }
    if !status.is_empty() && SLUG!="raw18" {args.push(format!("status={status}"));}
    if !sort.is_empty() {args.push(format!("sort={sort}"));}
    if !matches!(SLUG,"xoxocomics"|"nettruyenviet") && !(SLUG=="luottruyen" && q.is_empty()) {args.push(format!("keyword={}",encode(q)));}
    if SLUG=="luottruyen" {args.push("advancedSearch=true".into());}
    args.push(format!("page={n}"));
    if SLUG=="xoxocomics" {args.push("sort=0".into());}
    format!("{url}?{}",args.join("&"))
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue]) -> Reply<BookPage> {
    let names = selections(f,"genre");
    let dynamic = !matches!(SLUG, "nettruyens" | "toptruyen");
    let genre = if SLUG == "toptruyen" { selected_genres(f, TOP, "genre") }
        else if dynamic && listing=="search" && !names.is_empty()
            && (q.is_empty() || !matches!(SLUG,"xoxocomics"|"nettruyenviet")) {
            let route = if SLUG=="xoxocomics" { "comic-list" } else { SEARCH };
            let options = categories(&document(&format!("{BASE}/{route}"))?)?;
            remember(&options);
            wire_values(&names,&options)?.into_iter().next().ok_or(INVALID)?
        } else { String::new() };
    let url=route(listing,q,n,f,&genre);
    let doc=document(&url)?;
    if dynamic && n==1 && let Ok(options)=categories(&doc) { remember(&options); }
    let selector=if SLUG=="xoxocomics" && listing=="latest" {"li.row"} else {CARDS};
    let mut books=vec![];
    for row in doc.select(selector)? {
        let a=first(&row,"h3 a")?;
        let key=link(&url,&a.attr("href").ok_or(INVALID)?)?;
        books.push(BookItem {key,title:a.text(),author:None,cover_url:cover(&url,row.select_first("img")?.and_then(|v|attr(&v,ATTRS)))});
    }
    Ok(BookPage {books,has_next_page:doc.select_first(NEXT)?.is_some()})
}

pub fn details(key:&str) -> Reply<BookDetails> {
    let doc=document(key)?;
    let (title,author,description,status,genres,poster)=if regional() {
        ("h1.title-manga","li.author p.col-sm-8","p.detail-summary","li.status p.detail-info span","li.category p.detail-info a","img.image-comic")
    } else {
        ("h1.title-detail","li.author p.col-xs-8, li.author p.col-xs-10","div.detail-content div.shortened > *, div.detail-content p",
        "li.status p.col-xs-8, li.status p.col-xs-10","li.kind p.col-xs-8 a, li.kind p.col-xs-12 a","div.col-image img")
    };
    let summary=labels(&doc,description)?.join("\n");
    Ok(BookDetails {key:key.into(),title:first(&doc,title)?.text(),author:label(&doc,author)?,status:label(&doc,status)?,
        genres:labels(&doc,genres)?,description:(!summary.is_empty()).then_some(summary),
        cover_url:cover(key,doc.select_first(poster)?.and_then(|v|attr(&v,ATTRS)))})
}

fn form(url:String,body:String) -> Reply<String> {
    local(&url)?;
    let mut req=HostHttpRequest::post(url,body);
    req.headers.insert("x-requested-with".into(),"XMLHttpRequest".into());
    req.headers.insert("content-type".into(),"application/x-www-form-urlencoded".into());
    let res=http::request(&req)?;
    if res.final_url.starts_with(&format!("{BASE}/Account/Login")) {return Err("source.authentication".into());}
    response(res)
}

fn api_chapters(key:&str) -> Reply<Vec<ChapterRow>> {
    let mut slug=path(key)?.trim_end_matches('/').rsplit('/').next().ok_or(INVALID)?;
    let mut extra=String::new();
    if SLUG=="nettruyenco" {
        let (prefix,id)=slug.rsplit_once('-').ok_or(INVALID)?;
        slug=prefix;
        extra=format!("&comicId={}",encode(id));
    }
    let url=format!("{BASE}/Comic/Services/ComicService.asmx/ChapterList?slug={}{extra}",encode(slug));
    let mut req=HostHttpRequest::get(url);
    req.headers.insert("x-requested-with".into(),"XMLHttpRequest".into());
    let data:Value=serde_json::from_str(&response(http::request(&req)?)?).map_err(|_|INVALID)?;
    data["data"].as_array().ok_or(INVALID)?.iter().rev().map(|v| {
        let id=v["chapter_slug"].as_str().filter(|s|!s.contains(['?','/'])).ok_or(INVALID)?;
        let mut url=format!("{BASE}/truyen-tranh/{slug}/{id}");
        if SLUG=="nettruyenco" {url.push_str(&format!("/{}",v["chapter_id"].as_u64().ok_or(INVALID)?));}
        let mut c=chapter(url,v["chapter_name"].as_str().ok_or(INVALID)?.into())?;
        c.number=v["chapter_num"].as_f64().map(|v|v as f32);
        c.date_upload=v["updated_at"].as_str().and_then(|s|upload_date(s,None,false));
        Ok(c)
    }).collect()
}

pub fn chapters(key:&str) -> Reply<Vec<ChapterRow>> {
    if API_CHAPTERS {return api_chapters(key);}
    let mut rows=vec![];
    let mut url=key.to_owned();
    let mut visited=std::collections::BTreeSet::new();
    let mut seen=std::collections::BTreeSet::new();
    for page in 1..=8 {
        if !visited.insert(url.clone()) {return Err(INVALID.into());}
        let (doc,reference)=if SLUG=="luottruyen" {
            let id=path(key)?.rsplit_once('-').ok_or(INVALID)?.1;
            let html=form(format!("{BASE}/Story/ListChapterByStoryID"),format!("StoryID={}",encode(id)))?;
            (Node::parse(&html)?,None)
        } else {dated_document(&url)?};
        let selector=if SLUG=="luottruyen" {"li.row:not(.heading)"} else if regional() {
            "div.list-chapter li.row:not(.heading):not([style])"
        } else {"div.list-chapter li.row:not(.heading)"};
        for row in doc.select(selector)? {
            let Some(a)=row.select_first("a[href]")? else {continue};
            let href=link(&url,&a.attr("href").ok_or(INVALID)?)?;
            if !seen.insert(href.clone()) {continue;}
            if seen.len()>1600 {return Err(LIMIT.into());}
            let mut c=chapter(href,a.text())?;
            c.date_upload=label(&row,if regional() {".chapters + div"} else if SLUG=="xoxocomics" {"div.col-xs-3"} else {"div.col-xs-4"})?
                .and_then(|s|upload_date(&s,reference.as_deref(),SLUG!="xoxocomics"));
            rows.push(c);
        }
        if SLUG!="xoxocomics" {break;}
        let Some(next)=doc.select_first("ul.pagination a[rel=next]")?.and_then(|a|a.attr("href")) else {break};
        if page==8 {return Err(LIMIT.into());}
        url=link(&url,&next)?;
    }
    rows.reverse();
    Ok(rows)
}

pub fn pages(key:&str) -> Reply<Vec<String>> {
    let url=if SLUG=="xoxocomics" {
        let base=key.trim_end_matches('/');
        if base.ends_with("/all") {base.to_owned()} else {format!("{base}/all")}
    } else {key.to_owned()};
    let html=get(&url)?;
    let doc=Node::parse(&html)?;
    let attrs:&[&str]=match SLUG {"doctruyen3q"=>&["src","data-src"],"toptruyen"|"luottruyen"=>&["src"],_=>ATTRS};
    let mut urls=images(&doc,&url,PAGES,attrs)?;
    if urls.is_empty() && SLUG=="luottruyen" {
        urls=images(&doc,&url,".chapter-content img, .reading-content img, .content-chapter img, .reading-detail .page-chapter img[data-index]",attrs)?;
    }
    if urls.is_empty() && SLUG=="nettruyens" {
        let raw=html.split_once("CHAPTER_ID").and_then(|(_,s)|s.trim_start().strip_prefix('=')).ok_or(INVALID)?;
        let id:String=raw.trim().chars().take_while(char::is_ascii_digit).collect();
        if id.is_empty() {return Err(INVALID.into());}
        let data:Value=serde_json::from_str(&form(format!("{BASE}/ajax/image/list/chap/{id}?cache=0"),String::new())?).map_err(|_|INVALID)?;
        urls=images(&Node::parse(data["html"].as_str().ok_or(INVALID)?)?,&url,PAGES,attrs)?;
    }
    let mut seen=std::collections::BTreeSet::new();
    urls.retain(|v|seen.insert(v.clone()));
    Ok(urls)
}

fn from_link(url:&str) -> Reply<BookDetails> {
    let parts:Vec<_>=path(url)?.trim_end_matches('/').split('/').collect();
    let [directory,name,tail @ ..]=parts.as_slice() else {return Err(DENIED.into())};
    let expected=if matches!(SLUG,"raw18"|"nettruyens") {"manga"} else {"truyen-tranh"};
    if *directory!=expected {return Err(DENIED.into());}
    if SLUG=="luottruyen" {
        let numbered=|s:&str|s.rsplit_once('-').is_some_and(|(_,id)|!id.is_empty() && id.bytes().all(|b|b.is_ascii_digit()));
        if tail.is_empty() && numbered(name) {return details(url);}
        if tail.len()!=2 || !tail[0].starts_with("chapter-") {return Err(DENIED.into());}
        for a in document(url)?.select(".breadcrumb a[href]")? {
            let Some(parent)=a.attr("href").and_then(|v|link(url,&v).ok()) else {continue};
            if let Some(slug)=path(&parent)?.strip_prefix("truyen-tranh/")
                && !slug.contains('/') && slug.starts_with(&format!("{name}-")) && numbered(slug) {
                return details(&parent);
            }
        }
        return Err(INVALID.into());
    }
    if tail.len()>1 {return Err(DENIED.into());}
    details(&format!("{BASE}/{expected}/{name}"))
}
