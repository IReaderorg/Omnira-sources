//! Public Blogger feed and post adapters, Apache-2.0. See credited module list.
use crate::{reader::*, shared::*, SITE, MODULE, NAME, ART};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> { Vec::new() }

fn fixed() -> Option<(&'static str,&'static str)> {
    match MODULE {
        "oduto" => Some(("مانجا بوروتو","BORUTO: Two Blue Vortex")),
        "sinergiasincontrol" => Some(("feeds/posts/default",NAME)),
        _ => None,
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    if let Some((key,_)) = fixed() {
        return if path==key { Ok(()) } else { Err(DENIED.into()) };
    }
    if !dated(path) || local_path(&format!("/{path}"))? != path { return Err(DENIED.into()); }
    Ok(())
}

fn dated(path:&str) -> bool {
    let parts:Vec<_> = path.split('/').collect();
    parts.len()==3 && parts[0].len()==4 && parts[1].len()==2 && decimal(parts[0]).is_ok() &&
        decimal(parts[1]).is_ok() && parts[2].ends_with(".html")
}

fn feed(n:u32,size:u32) -> ResultOf<Value> {
    let index = (n-1)*size+1;
    let url = if MODULE=="oduto" {
        format!("{SITE}/feeds/posts/summary/-/{}?alt=json&max-results=500",encode_query_component("مانجا بوروتو"))
    } else { format!("{SITE}/feeds/posts/default?alt=json&start-index={index}&max-results={size}") };
    let mut data = json(&url)?;
    Ok(data["feed"].take())
}

fn post_path(row:&Value) -> ResultOf<String> {
    let link = array(&row["link"])?.iter().find(|v|v["rel"]=="alternate").ok_or(BAD)?;
    route(SITE,required(&link["href"])?)
}

fn card(row:&Value) -> ResultOf<Option<BookDetails>> {
    let Some(body) = string(&row["content"]["$t"]) else { return Ok(None); };
    let doc = public(Node::parse(&body)?)?;
    let images = doc.select("img")?;
    if images.len()<20 { return Ok(None); }
    let path = post_path(row)?;
    validate(&path)?;
    let raw = need(&images[0],"@data-src|src")?;
    Ok(Some(BookDetails {
        key:format!("{SITE}/{path}"),title:scalar(&row["title"]["$t"])?,
        status:Some("Completed".into()),cover_url:cover(Some(&raw)),description:None,author:None,genres:vec![],
    }))
}

pub fn catalog(_: &str,q:&str,n:u32,_:&[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let matches = |s:&str|s.to_lowercase().contains(&q.to_lowercase());
    let mut has_next_page = false;
    if let Some((key,title)) = fixed() {
        if n==1 && matches(title) { books.push(book(key,title,Some(ART))?); }
    } else if MODULE=="novelaschafas" {
        let url = format!("{SITE}/p/mangas.html");
        for row in page(&url)?.select(".post-body a.tarjeta-novel")? {
            let title = need(&row,".titulo-novel")?;
            if n!=1 || !matches(&title) { continue; }
            let path = href(&row)?;
            validate(&path)?;
            books.push(book(&path,&title,select(&row,"img@src")?.as_deref())?);
        }
    } else {
        let rows = feed(n,500)?;
        let entries = array(&rows["entry"])?;
        for row in entries {
            if let Some(item) = card(row)? && matches(&item.title) {
                books.push(book(&post_path(row)?,&item.title,item.cover_url.as_deref())?);
            }
        }
        has_next_page = entries.len()==500;
    }
    Ok(BookPage { books,has_next_page })
}

fn one_shot(path:&str) -> ResultOf<(BookDetails,String)> {
    for n in 1..=6 {
        let data = feed(n,500)?;
        let rows = array(&data["entry"])?;
        for row in rows {
            if post_path(row)? == path { return Ok((card(row)?.ok_or(DENIED)?,string(&row["published"]["$t"]).unwrap_or_default())); }
        }
        if rows.len()<500 { return Err(BAD.into()); }
    }
    Err(LIMIT.into())
}

pub fn details(path:&str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    if let Some((_,title))=fixed() {
        let arabic = MODULE=="oduto";
        return Ok(BookDetails {
            key,title:title.into(),cover_url:cover(Some(ART)),
            status:arabic.then(||"Ongoing".into()),
            author:Some(if arabic {"Masashi Kishimoto"} else {"Ender Wiggins"}.into()),
            genres:if arabic { ["شونين","دراما","خيال","أكشن","نينجا"].map(String::from).to_vec() } else { vec![] },
            description:(!arabic).then(||"Tira cómica sobre informática, frikis y sus frikismos, geeks, política y actualidad.".into()),
        });
    }
    if MODULE=="bendezomnihero" { return Ok(one_shot(path)?.0); }
    let doc = page(&key)?;
    Ok(BookDetails { key,title:need(&doc,".post-title")?,cover_url:cover(select(&doc,".post-body img@src")?.as_deref()),
        author:None,status:None,description:None,genres:vec![] })
}

pub fn chapters(path:&str,n:u32) -> ResultOf<ChapterPage> {
    let mut chapters=vec![];
    let mut dates=vec![];
    let mut more=false;
    if MODULE!="sinergiasincontrol" && n!=1 { return Err(BAD.into()); }
    if MODULE=="bendezomnihero" {
        let (_,date) = one_shot(path)?;
        chapters.push(chapter(path,path,"Oneshot",None)?);
        dates.push(date);
    } else if MODULE=="novelaschafas" {
        let doc = page(&format!("{SITE}/{path}"))?;
        for row in doc.select(".post-body a[href]")? {
            let Ok(id) = href(&row) else { continue; };
            if !dated(&id) { continue; }
            let text = row.text();
            let num = text.trim().parse::<f32>().ok();
            let title = if num.is_some() { format!("Capítulo {}",text.trim()) } else { text };
            chapters.push(chapter(path,&id,&title,num)?);
        }
    } else {
        let data = feed(n,150)?;
        let rows = array(&data["entry"])?;
        let total = string(&data["openSearch$totalResults"]["$t"]).and_then(|s|s.parse::<u32>().ok());
        more = MODULE=="sinergiasincontrol" && total.is_some_and(|v|v>n*150);
        for row in rows {
            if MODULE=="sinergiasincontrol" && !row["content"]["$t"].as_str().is_some_and(|v|v.contains("<img")) { continue; }
            let date = string(&row["published"]["$t"]).unwrap_or_default();
            let mut title = string(&row["title"]["$t"]).unwrap_or_else(||date.split('T').next().unwrap_or_default().to_string());
            if MODULE=="oduto" { title.push('\u{200f}'); }
            chapters.push(chapter(path,&post_path(row)?,&title,None)?);
            dates.push(date);
        }
        times(&mut chapters,&dates,None)?;
        chapters.reverse();
        dates.clear();
    }
    times(&mut chapters,&dates,None)?;
    Ok(ChapterPage { chapters, has_next_page:more })
}

pub fn images(_: &str,id:&str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    if MODULE=="novelaschafas" {
        let mut req = format!("{SITE}/feeds/posts/default?alt=json");
        parameter(&mut req,"path",&format!("/{id}"));
        let payload = json(&req)?;
        let body = required(&payload["feed"]["entry"][0]["content"]["$t"])?;
        return gallery(&public(Node::parse(body)?)?,&url,"img","src");
    }
    let doc = page(&url)?;
    if MODULE=="oduto" { return gallery(&doc,&url,"div#post-body img","src"); }
    let mut links = vec![];
    let excluded = doc.select(".post-body [rel=license] > img")?.into_iter().filter_map(|v|v.attr("src")).collect::<Vec<_>>();
    for img in doc.select(".post-body img")? {
        let raw = need(&img,"@data-src|src")?;
        if excluded.contains(&raw) { continue; }
        let link = at(&url,&raw)?;
        if MODULE=="bendezomnihero" {
            let site = origin(&link)?;
            if site!="https://blogger.googleusercontent.com" && !site.ends_with(".bp.blogspot.com") { continue; }
        }
        links.push(link);
    }
    direct(links)
}
