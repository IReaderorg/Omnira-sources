// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public as public;
use omnira_regional_video::{
    Guest, Site,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::season,
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::BTreeSet;

#[path = "../../egibest/src/choices.rs"]
pub mod choices;
use choices::Choices;

struct StarDima;

fn parent(path: &str) -> Option<&str> {
    public::catalog_path(path).ok()?;
    let base = path.split_once("/play/").or_else(||path.split_once("/episode/"))
        .map_or(path, |(prefix,_)|prefix).trim_end_matches('/');
    let (domain, name) = base.split_once('/')?;
    if !matches!(domain, "movie" | "tvshow") || name.is_empty() || name.contains('/') {
        return None;
    }
    Some(base)
}

fn related(work: &str, path: &str) -> bool {
    let (Some(left),Some(right)) = (parent(work),parent(path)) else {return false};
    public::target(left) == public::target(right)
}

fn entries(url: &str, more: bool) -> Result<BookPage> {
    let html = web::fetch::<StarDima>(url)?;
    let mut books = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(&html,"a[href*='/movie/'], a[href*='/tvshow/']", &[
        ("","href"), ("","title"), ("img","alt"), (".st-title, .title, .name, h2, h3, h4",""),
        ("img","src"), ("img","data-src"), ("",""),
    ],1024)? {
        let Some(link) = web::field(&row,0).and_then(|raw|raw.split(['?', '#']).next())
            .and_then(web::path::<StarDima>).and_then(parent) else {continue};
        let Some(title) = [1,2,3,6].into_iter().find_map(|n|web::field(&row,n))
            .filter(|name| !matches!(*name,"شاهد" | "Watch" | "تشغيل")) else {continue};
        let cover = web::field(&row,4).or_else(||web::field(&row,5));
        if let Some(item) = web::item::<StarDima>(link, title, cover)
            && seen.insert(item.key.clone())
        {
            if books.books.len() >= 512 { return Err(Failure::InvalidResponse); }
            books.books.push(item);
        }
    }
    books.has_next_page = more && !books.books.is_empty();
    Ok(books)
}

fn play_rows(path: &str, html:&str) -> Result<Vec<Episode>> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for row in web::rows(html, "a[href*='/play/'], a[href*='/episode/']",
        &[("", "href"), ("","title"), ("","")], 1024)?
    {
        let Some(target) = web::field(&row,0).and_then(web::path::<StarDima>)
            .filter(|s|related(path,s)) else {continue};
        let name = web::field(&row,1).or_else(||web::field(&row,2)).unwrap_or("تشغيل");
        let number = web::ordinal(name,&["الحلقة","episode"]);
        if let Some(ep) = public::episode::<StarDima>(target,name,number)
            && seen.insert(ep.target.clone())
        {
            out.push(ep);
        }
    }
    Ok(out)
}

fn selected_season(path:&str, body:&str) -> Result<Vec<Episode>> {
    let json:Value = serde_json::from_str(body).map_err(|_|Failure::InvalidResponse)?;
    let rows = json["episodes"].as_array().filter(|r|r.len()<=512).ok_or(Failure::InvalidResponse)?;
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for row in rows {
        if ["locked","premium","requiresLogin","drm","encrypted"].iter()
            .any(|&flag| !row[flag].is_null() && row[flag].as_bool()!=Some(false))
        {
            continue;
        }
        let Some(target) = row["watch_url"].as_str().and_then(web::path::<StarDima>)
            .filter(|s|related(path,s)) else {continue};
        let title = row["title"].as_str().unwrap_or("").trim();
        let number = web::ordinal(title,&["الحلقة","episode"])
            .or_else(||title.split_whitespace().next_back()?.parse().ok())
            .or_else(||row["episode_number"].as_u64().and_then(|v|u32::try_from(v).ok()))
            .filter(|n|*n>0 && *n<=999_999);
        let title = if title.is_empty() {
            let Some(n)=number else {continue};
            format!("الحلقة {n}")
        } else {
            title.to_owned()
        };
        if let Some(ep) = public::episode::<StarDima>(target,&title,number)
            && seen.insert(ep.target.clone())
        {
            out.push(ep);
        }
    }
    out.sort_by_key(|ep|ep.number.unwrap_or(u32::MAX));
    Ok(out)
}

fn watch_page(page: &str, html: &str) -> Result<Choices> {
    let mut options = Choices::default();
    public::player::<StarDima>(page, html, &mut options.direct)?;
    for row in web::rows(html,&choices::controls("iframe[src], [data-url]:not(video):not(source):not(track)"),&[
        ("","src"),("","data-url"),("","title"),("","data-drm"),("","data-license"),
        ("","data-headers"),("","data-encrypted"),("","hidden"),("","data-preview"),("","class"),
    ],64)? {
        if row[3..9].iter().any(Option::is_some)
            || web::field(&row,9).is_some_and(|s|s.split_whitespace().any(|c| matches!(c,"trailer"|"ad"|"preview"))) {
            continue;
        }
        if let Some(url)=web::field(&row,0).or_else(||web::field(&row,1)) {
            let label = web::field(&row, 2);
            if !options.registered(url, label) {
                public::add::<StarDima>(&mut options.direct, url, label)?;
            }
        }
    }
    Ok(options)
}

impl Web for StarDima {
    const ID: &'static str = "org.omnira.ar.stardima";
    const KEY: &'static str = "stardima";
    const NAME: &'static str = "StarDima";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://www.stardima.com";
    const INFO: &'static str = "تصفّح الأفلام والمسلسلات وحلقات كل موسم، وشغّل الروابط المباشرة المتاحة فقط.";
    const LISTS: &'static [(&'static str,&'static str)] = &[
        ("home","الرئيسية"),("latest","المضاف حديثاً"),("mosalsalat","مسلسلات"),("aflam","أفلام"),
    ];

    fn list(section:&str, n:u32) -> Result<BookPage> {
        let key = match section {
            "home" if n==1 => return entries(&format!("{}/",Self::BASE),false),
            "home" => return Ok(web::empty()),
            "latest" => "newrelases",
            "aflam" | "mosalsalat" => section,
            _ => return Err(Failure::Unsupported),
        };
        if n>50 { return Ok(web::empty()); }
        let suffix = if n>1 {format!("?page={n}")} else {String::new()};
        entries(&format!("{}/{key}{suffix}",Self::BASE), n<50)
    }

    fn search(q:&str, n:u32) -> Result<BookPage> {
        if n!=1 {return Ok(web::empty());}
        let page = format!("{}/search",Self::BASE);
        let first = entries(&web::query(&page,"query",q)?,false)?;
        if first.books.is_empty() {
            return entries(&web::query(&page,"q",q)?,false);
        }
        Ok(first)
    }

    fn catalog_path(raw:&str) -> Result<&str> {
        parent(raw).map(|_|raw).ok_or(Failure::InvalidResponse)
    }

    fn kind(path:&str) -> Result<&'static str> {
        if parent(path)!=Some(path) {return Err(Failure::InvalidResponse);}
        Ok(if path.starts_with("movie/") {"movie"} else {"series"})
    }

    fn details(path:&str, html:&str) -> Result<BookDetails> {
        web::info::<Self>(path,html,&[
            ("meta[property='og:title']","content"),("meta[property='og:description'], meta[name=description]","content"),
            ("meta[property='og:image']","content"), ("title",""),
        ], None)
    }

    fn episodes(path:&str, body:&str) -> Result<Vec<Episode>> {
        if body.trim_start().starts_with('{') && Self::kind(path)?=="series" {
            return selected_season(path,body);
        }
        let mut items = play_rows(path,body)?;
        if Self::kind(path)?=="movie" {
            let title = Self::details(path,body)?.title;
            if let Some(mut film) = items.into_iter().next() {
                film.title = title;
                film.number = None;
                return Ok(vec![film]);
            }
            let page = format!("{}/{path}",Self::BASE);
            watch_page(&page, body)?.available("movie")?;
            return Ok(vec![public::episode::<Self>(path,&title,None).ok_or(Failure::Unavailable)?]);
        }
        if items.iter().all(|ep|ep.number.is_some()) {
            items.sort_by_key(|ep|ep.number);
        }
        Ok(items)
    }

    fn playable(handle:&str) -> bool {
        let Some(path) = public::decode(handle) else {return false};
        let Some(root) = parent(&path) else {return false};
        if path==root {return root.starts_with("movie/");}
        path.strip_prefix(root).and_then(|p|p.strip_prefix("/play/").or_else(||p.strip_prefix("/episode/")))
            .is_some_and(|id|!id.is_empty() && !id.contains('/'))
    }

    fn selection(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
        let path = public::decode(handle).filter(|_|Self::playable(handle)).ok_or(Failure::Permission)?;
        let root = parent(&path).ok_or(Failure::Permission)?;
        if req.extraction()?.1.is_some() || edition.work_kind != Self::kind(root)? {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{path}",Self::BASE);
        watch_page(&page, &web::fetch::<Self>(&page)?)?.selected::<Self>(req, edition)
    }
}

// A season ID selects just one public episode list per index operation.
// The standard page cursor still pages through that list by exact episode.
fn seasons(html:&str) -> Result<Vec<(String,String)>> {
    let mut result = vec![];
    let mut rows = web::rows(html,"a.season-item[data-season-id]",&[("","data-season-id"),("","")],64)?;
    rows.extend(web::rows(html,"ul#episodes-list-container[data-initial-season-id]",&[("","data-initial-season-id")],2)?);
    for row in rows {
        let id = web::field(&row,0)
            .filter(|s|s.len()<=16 && s.bytes().all(|b|b.is_ascii_digit()))
            .ok_or(Failure::InvalidResponse)?;
        let name = web::field(&row,1)
            .filter(|s|s.len()<=256 && !s.chars().any(char::is_control));
        if let Some(i) = result.iter().position(|(key,_):&(String,String)|key==id) {
            if let Some(name)=name {result[i].1=name.into();}
        } else {
            result.push((id.to_string(),name.unwrap_or("الموسم").to_string()));
        }
    }
    Ok(result)
}

struct Catalog;

impl Site for Catalog {
    const ID:&'static str = StarDima::ID;
    const NAME:&'static str = StarDima::NAME;
    const LANG:&'static str = StarDima::LANG;
    const BASE:&'static str = StarDima::BASE;
    const INFO:&'static str = StarDima::INFO;
    const LISTS:&'static [(&'static str,&'static str)] = StarDima::LISTS;
    const HTML:bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn kind(path:&str) -> Result<&'static str> {StarDima::kind(path)}
    fn list(id:&str,n:u32) -> Result<BookPage> {StarDima::list(id,n)}
    fn search(q:&str,n:u32) -> Result<BookPage> {StarDima::search(q,n)}
    fn details(path:&str) -> Result<BookDetails> {Hosted::<StarDima>::details(path)}
    fn links(req:&Request, handle:&str, key:&str) -> Result<Page> {Hosted::<StarDima>::links(req,handle,key)}

    fn episodes(req:&Request) -> Result<Page> {
        let root = &req.work_key;
        if Self::kind(root)?=="movie" {
            return Hosted::<StarDima>::episodes(req);
        }
        let body = web::fetch::<StarDima>(&format!("{}/{root}",Self::BASE))?;
        let entries = play_rows(root,&body)?;
        let player = match entries.iter().find(|e|e.target.contains("/play/")) {
            Some(entry) => {
                let path = public::decode(&entry.target).ok_or(Failure::InvalidResponse)?;
                Some(web::fetch::<StarDima>(&format!("{}/{path}",Self::BASE))?)
            }
            None => None,
        };
        let groups = seasons(player.as_deref().unwrap_or(&body))?;
        if groups.is_empty() {
            return StarDima::episode_page(req, &body);
        }
        let (pos,after) = match req.cursor.as_deref() {
            Some(raw) => {
                let (id,after) = raw.split_once(':').ok_or(Failure::Stale)?;
                let pos = groups.iter().position(|(k,_)|k==id).ok_or(Failure::Stale)?;
                (pos, (!after.is_empty()).then(||after.to_owned()))
            }
            None => (0,None),
        };
        let (id,name) = &groups[pos];
        let data = web::fetch::<StarDima>(&format!("{}/series/season/{id}",Self::BASE))?;
        if !data.trim_start().starts_with('{') {return Err(Failure::InvalidResponse);}
        let mut page = StarDima::episode_page(&Request{cursor:after,..req.clone()},&data)?;
        let number = web::ordinal(name,&["الموسم","season"]).filter(|n| (1..=999999).contains(n));
        let group = season(&format!("sid-{id}"),name,number);
        for episode in &mut page.work.parts {
            episode.collection_key = Some(group.key.clone());
        }
        page.work.collections.push(group);
        page.next_cursor = match page.next_cursor {
            Some(next) => Some(format!("{id}:{next}")),
            None => groups.get(pos+1).map(|(id,_)|format!("{id}:")),
        };
        Ok(page)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Catalog, 3>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_watch_urls_and_renumbering_do_not_change_the_selected_series() {
        let body = r#"{"episodes":[{"watch_url":"/tvshow/other/play/1","title":"Episode 1"},
            {"watch_url":"https://outside.example.org/tvshow/river/play/3","title":"Episode 3"},
            {"watch_url":"/tvshow/river/play/9","title":"Episode 8","episode_number":2}]}"#;
        let rows = selected_season("tvshow/river",body).expect("public list");
        assert_eq!(rows.len(),1);
        assert_eq!(rows[0].number,Some(8));
        assert_eq!(rows[0].target,"tvshow/river/play/9");
    }
}
