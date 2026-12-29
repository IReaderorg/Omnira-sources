// SPDX-License-Identifier: Apache-2.0
// Public portions of Keiyoushi GalleryAdults.kt and its registered overrides.
// No authentication, favourites, age confirmation, tracking or guessed page counts.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use serde_json::Value;

const IMG:&[&str]=&["data-cfsrc","data-src","data-lazy-src","srcset","src"];

pub const RELATED: Option<Related> = Some(related);

pub fn direct() -> Option<LinkHandler> { Some(from_link) }

pub fn filters() -> Vec<FilterDef> {
    let mut defs=vec![];
    if LANGUAGES.len()>1 {defs.push(choice("language","Language",LANGUAGES));}
    if SLUG!="nhentaiwebsite" {
        let orders:&[&str]=match SLUG {
            "nhentaito"=>&["relevance","newest","most-favorited","most-liked"],
            "hentainame"=>&["Relevance","date","popular"],
            "hentaiera"|"imhentai"|"hentaizap"|"hentaienvy"=>&["Popular","Latest","Downloads","Top rated"],
            _=>&["Popular","Latest"],
        };
        defs.push(choice("sort","Sort",orders));
    }
    if SLUG=="nhentaito" {
        defs.extend([input("exclude","Exclude tags"),input("min_pages","Minimum pages"),input("max_pages","Maximum pages")]);
    }
    if matches!(SLUG,"hentaiera"|"imhentai"|"hentaizap"|"hentaienvy") {
        for (id,name) in CATEGORY_KEYS {defs.push(choice(id,name,&["Include","Exclude"]));}
    }
    if matches!(SLUG,"hentaienvy"|"imhentai") {
        for (id,name) in ADVANCED {defs.push(input(id,name));}
    }
    if matches!(SLUG,"asmhentai"|"hentaiclap"|"hentaienvy"|"hentaiera"|"hentairox"|"hentaizap"|"imhentai"|"nhentaito"|"nhentaixxx") {
        defs.push(choice("speechless","Without dialogue",&["All","Only"]));
    }
    defs
}

const CATEGORY_KEYS:[(&str,&str);6]=[("m","Manga"),("d","Doujinshi"),("w","Western"),("i","Image set"),("a","Artist CG"),("g","Game CG")];
const ADVANCED:[(&str,&str);5]=[("tag","Tags"),("parody","Parodies"),("artist","Artists"),("character","Characters"),("group","Groups")];

fn advanced_terms(f:&[FilterValue])->Vec<String> {
    let mut terms=vec![];
    for (id,_) in ADVANCED {
        for raw in field(f,id).split(',').map(str::trim).filter(|s|!s.is_empty()) {
            let sign=if raw.starts_with('-') {"-"} else {"%2B"};
            let text=raw.trim_start_matches('-').trim_matches('"').trim();
            if !text.is_empty() {
                terms.push(format!("{sign}{id}:%22{}%22",encode(text).replace("%20","+")));
            }
        }
    }
    terms
}

fn gallery(key:&str) -> Reply<&str> {
    if !MATURE {return Err(DENIED.into());}
    let (prefix,id)=path(key)?.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    if prefix!=PREFIX || id.is_empty() || !id.bytes().all(|v|v.is_ascii_digit()) {return Err(DENIED.into());}
    Ok(id)
}

fn public(url:&str) -> Reply<Node> {
    Ok(public_listing(url)?.0)
}

fn public_listing(url:&str) -> Reply<(Node,Option<String>)> {
    if !MATURE { return Err(DENIED.into()); }
    let (doc,reference)=dated_document(url)?;
    if doc.select_first("input[value=Login], button[name=go_login]")?.is_some() {return Err("source.authentication".into());}
    Ok((doc,reference))
}

fn route(listing:&str,q:&str,n:u32,f:&[FilterValue],lang:&str) -> String {
    let sort=field(f,"sort");
    let popular=listing=="popular" || (listing=="search" && sort!="Latest");
    let search=listing=="search" && !q.is_empty();
    let all=lang=="all";
    let mut query=encode(q).replace("%20","+");
    if SLUG=="hentaifox" && !all && search { query.push_str(&format!("+{lang}")); }
    if listing=="search" && field(f,"speechless")=="Only" && (SLUG!="nhentaixxx" || lang=="english") {
        let extra=if popular {"/popular"} else {""};
        return format!("{BASE}/language/speechless{extra}/?page={n}");
    }
    if SLUG=="hentainame" {
        if !search {return format!("{BASE}/new/?p={n}");}
        let slug=encode(&q.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-"));
        return if matches!(sort,"date"|"popular") {format!("{BASE}/search/{slug}/?sort={sort}&p={n}")}
            else {format!("{BASE}/search/{slug}/?p={n}")};
    }
    if SLUG=="nhentaito" {
        let query=if q.is_empty() {"*"} else {&query};
        let order=match listing {"latest"=>"newest","popular"=>"most-favorited",_ if sort.is_empty()=>"relevance",_=>sort};
        let mut url=format!("{BASE}/search?q={query}&sort={}",encode(order));
        for k in ["exclude","min_pages","max_pages"] {
            if !field(f,k).is_empty() {url.push_str(&format!("&{k}={}",encode(field(f,k))));}
        }
        if !all {url.push_str(&format!("&lang={lang}"));}
        return format!("{url}&page={n}");
    }
    if SLUG=="nhentaiwebsite" && search {return format!("{BASE}/search?q={query}&page={n}");}
    let advanced=if listing=="search" && matches!(SLUG,"hentaienvy"|"imhentai") {advanced_terms(f)} else {vec![]};
    if listing=="search" && (matches!(SLUG,"hentaiera"|"hentaizap"|"imhentai") || !advanced.is_empty()) {
        let mut args=vec![];
        for (label,id) in [("Popular","pp"),("Latest","lt"),("Downloads","dl"),("Top rated","tr")] {
            args.push(format!("{id}={}",u8::from(sort==label || (sort.is_empty() && id=="pp"))));
        }
        for (idx,(key,_)) in CATEGORY_KEYS.iter().enumerate() {
            let id=if SLUG=="hentaiera" {["mg","dj","ws","is","ac","gc"][idx]} else {*key};
            args.push(format!("{id}={}",u8::from(field(f,key)!="Exclude")));
        }
        for (label,id) in [("english","en"),("japanese","jp"),("spanish","es"),("french","fr"),("korean","kr"),("german","de"),("russian","ru")] {
            args.push(format!("{id}={}",u8::from(all || lang==label)));
        }
        if !advanced.is_empty() {
            let path=if SLUG=="hentaienvy" {"advanced-search"} else {"advsearch"};
            return format!("{BASE}/{path}/?{}&key={}&page={n}",args.join("&"),advanced.join("+"));
        }
        return format!("{BASE}/search/?{}&key={query}&page={n}",args.join("&"));
    }
    if search || (all && popular && matches!(SLUG,"hentaiera"|"nhentaixxx")) {
        let sort=if popular {"&sort=popular"} else {""};
        return format!("{BASE}/search/?{SEARCH_KEY}={query}{sort}&page={n}");
    }
    if SLUG=="hentairox" && all {
        return if popular {format!("{BASE}/search/?sort=popular&page={n}")} else {format!("{BASE}/search/?page={n}")};
    }
    let mut url=BASE.to_owned();
    if !all {url.push_str(&format!("/language/{lang}"));}
    if popular && LATEST && !(all && LIMITED_LATEST) {url.push_str("/popular");}
    if SLUG=="hentaifox" {
        if all && n==2 {return format!("{BASE}/page/2/");}
        return format!("{url}/pag/{n}/");
    }
    format!("{url}/?page={n}")
}

fn matching(row:&Node,lang:&str) -> Reply<bool> {
    if lang=="all" {return Ok(true);}
    if !FLAG.is_empty() {
        let href=row.select_first(FLAG)?.and_then(|n|n.attr("href")).unwrap_or_default();
        return Ok(href.trim_end_matches('/').rsplit('/').next()==Some(lang));
    }
    if matches!(SLUG,"hentaifox"|"nhentaixxx") {
        let code=match (SLUG,lang) {
            (_,"english")=>"1",("hentaifox","japanese")=>"5",("hentaifox","chinese")=>"6",
            ("hentaifox","korean")=>"11",(_,"japanese")=>"2",(_,"chinese")=>"3",_=>return Ok(false),
        };
        return Ok(row.attr("data-languages").is_some_and(|s|s.split_whitespace().any(|v|v==code)));
    }
    Ok(true)
}

fn image(node:&Node) -> Option<String> {
    attr(node,IMG).and_then(|s|s.split_whitespace().next().map(str::to_owned))
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue]) -> Reply<BookPage> {
    let lang=field(f,"language");
    let lang=if lang.is_empty() {LANGUAGES[0]} else if LANGUAGES.contains(&lang) {lang} else {return Err(DENIED.into())};
    if listing=="latest" && LIMITED_LATEST && lang=="all" {return Err(UNSUPPORTED.into());}
    if listing=="search" && q.parse::<u64>().is_ok() && q.bytes().all(|v|v.is_ascii_digit()) {
        let item=details(&format!("{BASE}/{PREFIX}/{q}/"))?;
        return Ok(BookPage {books:vec![BookItem {key:item.key,title:item.title,cover_url:item.cover_url,author:item.author}],has_next_page:false});
    }
    let url=route(listing,q,n,f,lang);
    let doc=public(&url)?;
    let books=cards(&doc,&url,lang,!q.is_empty())?;
    Ok(BookPage {books,has_next_page:doc.select_first(NEXT)?.is_some()})
}

fn info(doc:&Node,kind:&str) -> Reply<Vec<String>> {
    if SLUG=="hentaifox" {return labels(doc,&format!("ul.{} a",kind.to_lowercase()));}
    let inner=match SLUG {
        "hentaienvy"=>".hnv-gallery-tag__name","hentaizap"=>".hz-gallery-tag__name",
        "hentairox"=>".hr-gallery-tag__name","asmhentai"=>".tag",
        "nhentaito"|"nhentaiwebsite"=>".name","nhentaixxx"=>".tag_name",_=>"",
    };
    let mut items=vec![];
    for section in doc.select(SECTION)? {
        if !section.text().to_lowercase().contains(&kind.to_lowercase()) {continue;}
        for tag in section.select(VALUE)? {
            let child=if inner.is_empty() {None} else {label(&tag,inner)?};
            let text=child.unwrap_or_else(||tag.text());
            for name in text.split('|').map(str::trim).filter(|s|!s.is_empty()) {items.push(name.to_string());}
            if let Some(other)=label(&tag,".split_tag")? {
                let name=other.trim_start_matches('|').trim();
                if !name.is_empty() {items.push(name.to_string());}
            }
        }
        break;
    }
    items.sort();
    items.dedup();
    Ok(items)
}

fn gallery_language(names:Vec<String>)->Option<String> {
    let mut codes=std::collections::BTreeSet::new();
    for name in names {
        let code=match name.trim().to_lowercase().as_str() {
            "english"=>"en","japanese"=>"ja","chinese"=>"zh","korean"=>"ko","spanish"=>"es",
            "french"=>"fr","german"=>"de","russian"=>"ru","italian"=>"it","portuguese"=>"pt",
            "arabic"=>"ar","vietnamese"=>"vi","indonesian"=>"id","thai"=>"th","turkish"=>"tr",
            "dutch"=>"nl","polish"=>"pl","ukrainian"=>"uk","hungarian"=>"hu","swedish"=>"sv",
            "czech"=>"cs","greek"=>"el","finnish"=>"fi","danish"=>"da","norwegian"=>"no",
            "romanian"=>"ro","hindi"=>"hi","persian"=>"fa","malay"=>"ms",_=>continue,
        };
        codes.insert(code);
    }
    if codes.len()>1 {Some("mul".into())} else {codes.first().map(|v|(*v).to_string())}
}

pub fn details(key:&str) -> Reply<BookDetails> {
    gallery(key)?;
    let node=first(&public(key)?,DETAIL)?;
    let mut creators=info(&node,"Artists")?;
    if creators.is_empty() {creators=info(&node,"Groups")?;}
    Ok(BookDetails {key:key.into(),title:first(&node,"h1")?.text(),author:(!creators.is_empty()).then(||creators.join(", ")),
        description:None,status:Some("Completed".into()),genres:info(&node,"Tags")?,
        cover_url:cover(key,node.select_first(COVER)?.as_ref().and_then(image))})
}

pub fn chapters(key:&str) -> Reply<Vec<ChapterRow>> {
    gallery(key)?;
    let (doc,reference)=public_listing(key)?;
    let node=first(&doc,DETAIL)?;
    let groups=info(&node,"Groups")?.join(", ");
    let mut row=chapter(key.into(),"Chapter".into())?;
    row.scanlator=(!groups.is_empty()).then_some(groups);
    if LANG=="multi" {row.language=gallery_language(info(&node,"Languages")?);}
    if matches!(SLUG,"hentaienvy"|"hentaizap") {
        let id=gallery(key)?;
        let current=first(&doc,"[data-gallery-id]")?.attr("data-gallery-id").ok_or(INVALID)?;
        if current!=id {return Err(DENIED.into());}
        row.deferred=Some(DeferredGallery {count:page_count(&doc)?,image:reader_image});
    }
    let date=match SLUG {
        "hentainame"=>label(&doc,"#info time")?,
        "nhentaiwebsite"=>doc.select_first("#info time[datetime]")?.and_then(|n|n.attr("datetime")),
        "nhentaito"=>doc.select_first(".tags time")?.and_then(|n|n.attr("datetime")),
        "hentaiclap"=>label(&doc,".added")?.map(|s|s.trim_start_matches("Uploaded ").to_string()),
        "hentaifox"=>labels(&doc,".pages")?.iter().find_map(|s|s.strip_prefix("Posted: ").map(str::to_owned)),
        _=>label(&doc,".uploaded")?,
    };
    row.date_upload=date.and_then(|s|upload_date(&s,reference.as_deref(),false));
    Ok(vec![row])
}

fn value(doc:&Node,name:&str) -> Reply<String> {
    let text=first(doc,&format!("input[id='{name}']"))?.attr("value").ok_or(INVALID)?;
    if text.is_empty() || !text.bytes().all(|c|c.is_ascii_alphanumeric() || matches!(c,b'-'|b'_'|b'/')) {return Err(INVALID.into());}
    Ok(text)
}

fn page_count(doc:&Node) -> Reply<usize> {
    let text=match SLUG {
        "hentainame"|"nhentaiwebsite"=>labels(doc,"#info > div")?.into_iter().find(|s|s.ends_with(" pages") || s.ends_with(" page")).ok_or(INVALID)?,
        "hentaienvy"|"hentaizap"=>first(doc,"[data-total-pages]")?.attr("data-total-pages").ok_or(INVALID)?,
        "nhentaito"=>info(doc,"Pages")?.into_iter().next().ok_or(INVALID)?,
        _=>value(doc,COUNT)?,
    };
    text.split_whitespace().next().and_then(|v|v.parse().ok()).filter(|n|(1..=512).contains(n)).ok_or_else(||LIMIT.into())
}

fn mapped(doc:&Node,key:&str,data:&str) -> Reply<Vec<String>> {
    let table=serde_json::Deserializer::from_str(data).into_iter::<Value>().next().ok_or(INVALID)?.map_err(|_|INVALID)?;
    let map=table.as_object().ok_or(INVALID)?;
    if map.len()>512 {return Err(LIMIT.into());}
    let dir=value(doc,DIR)?;
    let id=value(doc,LOAD_ID)?;
    let host=if let Ok(server)=value(doc,SERVER) {
        if !server.bytes().all(|b|b.is_ascii_digit()) {return Err(INVALID.into());}
        format!("https://{SERVER_PREFIX}{server}.{}",&SITE[8..])
    } else {
        let img=image(&first(doc,COVER)?).ok_or(INVALID)?;
        origin(&absolute(key,&img)?)?.to_owned()
    };
    let mut pages=vec![];
    for (page,info) in map {
        let n=page.parse::<u32>().map_err(|_|INVALID)?;
        let ext=match info.as_str().ok_or(INVALID)?.split(',').next() {
            Some("p")=>"png",Some("b")=>"bmp",Some("g")=>"gif",Some("w")=>"webp",Some("j")=>"jpg",_=>return Err(INVALID.into()),
        };
        pages.push((n,format!("{host}/{dir}/{id}/{n}.{ext}")));
    }
    pages.sort_by_key(|v|v.0);
    Ok(pages.into_iter().map(|v|v.1).collect())
}

fn more_previews(doc:&Node, id:&str, loaded:usize, count:usize) -> Reply<Vec<Node>> {
    // Only anonymous provider forms. A session-bound form needs separate support.
    if doc.select_first("[name=csrf-token]")?.is_some() {return Err(DENIED.into());}
    let gallery_id=value(doc,if SLUG=="asmhentai" {LOAD_ID} else {"gallery_id"})?;
    if gallery_id!=id {return Err(DENIED.into());}
    let group=encode(&value(doc,LOAD_ID)?);
    let directory=encode(&value(doc,DIR)?);
    let body=if SLUG=="asmhentai" {
        format!("id={group}&dir={directory}&visible_pages={loaded}&t_pages={count}&type=2")
    } else {
        let mut body=format!("u_id={id}&g_id={group}&img_dir={directory}&visible_pages={loaded}&total_pages={count}&type=2");
        if let Ok(server)=value(doc,SERVER) {
            if !server.bytes().all(|v|v.is_ascii_digit()) {return Err(INVALID.into());}
            body.push_str(&format!("&server={server}"));
        }
        body
    };
    let dir=if SLUG=="hentaifox" {"includes"} else {"inc"};
    let mut req=HostHttpRequest::post(format!("{BASE}/{dir}/thumbs_loader.php"),body);
    req.headers.insert("content-type".into(),"application/x-www-form-urlencoded".into());
    let fragment=Node::parse(&response(http::request(&req)?)?)?;
    fragment.select("a img")
}

fn reader_image(key:&str,n:usize) -> Reply<String> {
    let id=gallery(key)?;
    if !(1..=512).contains(&n) {return Err(LIMIT.into());}
    let url=format!("{BASE}/{READER}/{id}/{n}/");
    let img=first(&public(&url)?,"img#gimg, img#fimg, img#readerImg")?;
    absolute(&url,&image(&img).ok_or(INVALID)?)
}

pub fn pages(key:&str) -> Reply<Vec<String>> {
    let id=gallery(key)?;
    if matches!(SLUG,"hentaiclap"|"hentairox") {
        let doc=public(&format!("{BASE}/{READER}/{id}/1/"))?;
        if SLUG=="hentaiclap" {
            let html=doc.outer_html();
            return mapped(&doc,key,html.split_once("var g_th = ").ok_or(INVALID)?.1);
        }
        let script=first(&doc,"script#readerPagesJson")?.outer_html();
        let json=script.split_once('>').and_then(|(_,s)|s.rsplit_once("</script>")).ok_or(INVALID)?.0;
        let pages:Vec<Value>=serde_json::from_str(json).map_err(|_|INVALID)?;
        let img=image(&first(&doc,"img#readerImg")?).ok_or(INVALID)?;
        let dir=img.rsplit_once('/').ok_or(INVALID)?.0;
        return pages.iter().map(|v| {
            let n=v["page"].as_u64().ok_or(INVALID)?;
            let ext=v["ext"].as_str().filter(|s|matches!(*s,"jpg"|"jpeg"|"webp"|"png"|"gif")).ok_or(INVALID)?;
            absolute(key,&format!("{dir}/{n}.{ext}"))
        }).collect();
    }
    let doc=public(key)?;
    first(&doc,DETAIL)?;
    if matches!(SLUG,"hentainame"|"nhentaiwebsite") {
        let img=image(&first(&doc,COVER)?).ok_or(INVALID)?;
        let dir=img.rsplit_once('/').ok_or(INVALID)?.0;
        return (1..=page_count(&doc)?).map(|n|absolute(key,&format!("{dir}/{n}.webp"))).collect();
    }
    let html=doc.outer_html();
    if let Some((_,data))=html.split_once("$.parseJSON('") {
        let map=if SLUG=="nhentaixxx" {data.split_once("\"fl\":").ok_or(INVALID)?.1} else {data};
        return mapped(&doc,key,map);
    }
    if matches!(SLUG,"hentaienvy"|"hentaizap") {
        let count=page_count(&doc)?;
        let gallery=first(&doc,"[data-gallery-id]")?.attr("data-gallery-id").ok_or(INVALID)?;
        if gallery!=id || count>8 {return Err(LIMIT.into());}
        return (1..=count).map(|n| reader_image(key,n)).collect();
    }
    let mut thumbs=doc.select(&format!("{PREVIEW} a img"))?;
    let count=if SLUG=="asmhentai" && doc.select_first("input[id=t_pages]")?.is_none() && (1..=10).contains(&thumbs.len()) {
        thumbs.len()
    } else { page_count(&doc)? };
    if thumbs.len()<count {
        thumbs.extend(more_previews(&doc,id,thumbs.len(),count)?);
    }
    // A partial gallery must not be presented as a complete chapter.
    if thumbs.len()!=count {return Err(UNSUPPORTED.into());}
    thumbs.iter().map(|n| {
        let url=image(n).ok_or(INVALID)?;
        let (prefix,ext)=url.rsplit_once('.').ok_or(INVALID)?;
        let full=prefix.strip_suffix('t').ok_or(INVALID)?;
        absolute(key,&format!("{full}.{ext}"))
    }).collect()
}

fn from_link(url:&str) -> Reply<BookDetails> {
    let id=path(url)?.split('/').nth(1).ok_or(DENIED)?;
    details(&format!("{BASE}/{PREFIX}/{id}/"))
}

fn cards(doc:&Node,url:&str,lang:&str,filter_language:bool) -> Reply<Vec<BookItem>> {
    let mut books=vec![];
    for row in doc.select(CARDS)? {
        if filter_language && !matching(&row,lang)? {continue;}
        let href=if LINK.is_empty() {row.attr("href")} else {row.select_first(LINK)?.and_then(|a|a.attr("href"))};
        let Some(mut href)=href else {continue};
        if SLUG=="nhentaiwebsite" {href=href.replace("/read/","/g/");}
        let Ok(key)=link(url,&href) else {continue};
        if gallery(&key).is_err() {continue;}
        let Some(title)=label(&row,TITLE)? else {continue};
        books.push(BookItem {key,title,author:None,cover_url:cover(url,row.select_first(THUMB)?.as_ref().and_then(image))});
    }
    Ok(books)
}

fn related(key:&str) -> Reply<Vec<BookItem>> {
    let id=gallery(key)?;
    let doc=if SLUG=="hentairox" {
        let data:Value=serde_json::from_str(&get(&format!("{BASE}/api/gallery/{id}/related"))?).map_err(|_|INVALID)?;
        Node::parse(data["html"].as_str().ok_or(INVALID)?)?
    } else {public(key)?};
    let saved=preferred_language();
    let lang=saved.as_ref().map_or(LANGUAGES[0],|f|f.value.as_str());
    cards(&doc,key,lang,true)
}
