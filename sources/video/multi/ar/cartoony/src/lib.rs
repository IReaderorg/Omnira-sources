// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public::{Feed, Records};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookItem, BookPage},
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Cartoony;

fn numeric(text:&str)->Option<u32>{
    let id = text.parse::<u32>().ok()?;
    (id>0 && id<=i32::MAX as u32 && text==id.to_string()).then_some(id)
}

fn id(value:&Value)->Option<u32>{
    if let Some(num) = value.as_u64() {
        return (num>0 && num<=i32::MAX as u64).then_some(num as u32);
    }
    numeric(value.as_str()?)
}

fn coordinate(key:&str)->Option<(&'static str,u32)> {
    let (kind,raw)=key.split_once('/')?;
    let id = numeric(raw)?;
    match kind {
        "movie"=>Some(("movie",id)),
        "series"=>Some(("series",id)),
        _=>None,
    }
}

fn episode_key(key:&str) -> Option<(&'static str,u32,u32)> {
    let (owner, ep) = key.rsplit_once('/')?;
    let (kind, show) = coordinate(owner)?;
    Some((kind,show,numeric(ep)?))
}

fn visible(row:&Value)->bool {
    row.is_object() && ["adult","nsfw","requiresAuth","requiresLogin","isPremium","premium","locked","encrypted","drm","protected"]
        .iter().all(|&key|row[key].is_null() || row[key].as_bool()==Some(false))
        && ["encryptedData","iv","headers","cookie","referer","license","proxy","cdn_stream_private_id"]
            .iter().all(|&key|row[key].is_null())
        && (row["min_age"].is_null() || id(&row["min_age"]).is_some_and(|age|age<18))
}

fn plain(body:&str) -> Result<Value> {
    let value: Value=serde_json::from_str(body).map_err(|_|Failure::InvalidResponse)?;
    if value.get("encryptedData").is_some() || value.get("iv").is_some() {return Err(Failure::Permission);}
    Ok(value)
}

fn text(value:&Value,max:usize) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty() && s.len()<=max && !s.chars().any(char::is_control))
}

fn normalized(s:&str)->String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(|c|match c{
        'أ'|'إ'|'آ'=>'ا', 'ة'=>'ه','ى'=>'ي', c=>c,
    }).collect()
}

fn title_row(row:&Value) -> Option<(String,BookItem)> {
    if !visible(row) {return None;}
    let id = id(&row["id"])?;
    let title = text(&row["title"],512)?;
    let category = row["category"].as_str().unwrap_or_default();
    let kind=if category.contains("فيلم") || crate::id(&row["episodes_count"])==Some(1) {"movie"} else {"series"};
    let key = format!("{kind}/{id}");
    let poster = text(&row["poster_cover"],256).filter(|s|
        s.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'.'|b'_'|b'-'))
            && !s.contains("..") && !s.starts_with('.'));
    let book = BookItem {
        key:format!("{}/{key}",Cartoony::BASE),title:title.to_owned(),author:None,
        cover_url:poster.map(|image|format!("{}/assets/img/posters/{image}",Cartoony::BASE)),
    };
    Some((key,book))
}

fn entries(body:&str,section:&str,query:Option<&str>,n:u32) -> Result<BookPage> {
    let data=plain(body)?;
    let all=data.as_array().filter(|s|s.len()<=8192).ok_or(Failure::InvalidResponse)?;
    let needle=query.map(normalized);
    if needle.as_deref()==Some("") {return Ok(web::empty());}
    let mut seen=BTreeSet::new();
    let mut hits=vec![];
    for row in all {
        let Some((key,book))=title_row(row) else {continue};
        let category=text(&row["category"],512).unwrap_or_default();
        if (section=="movies" && !key.starts_with("movie/"))
            || (section=="anime" && !normalized(category).contains("انمي") && !category.to_lowercase().contains("anime"))
            || !seen.insert(key)
        {continue;}
        if let Some(q)=needle.as_deref()
            && ![Some(book.title.as_str()),Some(category),text(&row["description"],8192)].into_iter()
                .flatten().any(|s|normalized(s).contains(q))
        {continue;}
        let rating=row["rating"].as_f64().or_else(||row["rating"].as_str()?.parse().ok()).unwrap_or(0.);
        hits.push((rating,book));
    }
    if matches!(section,"top"|"movies"){hits.sort_by(|a,b|b.0.total_cmp(&a.0));}
    let offset=(n as usize -1)*40;
    Ok(BookPage {
        has_next_page:hits.len()>offset+40,
        books:hits.into_iter().skip(offset).take(40).map(|(_,item)|item).collect(),
    })
}

fn episodes_for(key:&str, body:&str)->Result<Vec<Episode>> {
    let (kind,show)=coordinate(key).ok_or(Failure::Permission)?;
    let data=plain(body)?;
    let list=data.as_array().filter(|v|v.len()<=512).ok_or(Failure::InvalidResponse)?;
    let mut out=vec![];
    let mut seen=BTreeSet::new();
    for row in list {
        if !visible(row) || !belongs(row,show) {continue;}
        // The alternate CDN branch constructs a media path from video_id.
        // This guest only follows the explicit legacy streamUrl response.
        if text(&row["video_id"],4096).is_some_and(|v|v.len()>10){continue;}
        let Some(ep)=id(&row["id"]) else {continue};
        if !seen.insert(ep){return Err(Failure::Stale);}
        let number=id(&row["order_id"]).filter(|v| *v<=999_999);
        let Some(title)=text(&row["title"],512).map(str::to_owned)
            .or_else(||number.map(|n|format!("الحلقة {n}"))) else {continue};
        out.push(Episode {target:format!("{key}/{ep}"), title,number,season:None});
    }
    out.sort_by_key(|e|e.number.unwrap_or(u32::MAX));
    if kind=="movie" {
        if out.len()>1 {return Err(Failure::Stale);}
        for ep in &mut out {ep.number=None;}
    }
    Ok(out)
}

fn belongs(row:&Value,show:u32)->bool {
    ["showId","show_id","tv_series_id"].iter().all(|&k| row.get(k).is_none_or(|v|id(v)==Some(show)))
}

fn episode_feed(show:u32)->Result<String>{
    web::fetch::<Cartoony>(&format!("{}/api/episodes?id={show}",Cartoony::BASE))
}

impl Records for Cartoony {
    fn catalog()->Result<String>{
        web::fetch::<Self>(&format!("{}/api/tvshows",Self::BASE))
    }
    fn selected(key:&str)->Result<String>{
        let (_,show)=coordinate(key).ok_or(Failure::Permission)?;
        let _ = Self::details(key,&Self::catalog()?)?;
        episode_feed(show)
    }
}

impl Web for Cartoony {
    const ID: &'static str = "org.omnira.ar.cartoony";
    const KEY: &'static str = "cartoony";
    const NAME: &'static str = "Cartoony";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://cartoony.net";
    const INFO: &'static str = "دليل كرتوني العام القديم مع اختيار الحلقة وفحص تطابق المسلسل قبل فتح الرابط المباشر.";
    const LISTS: &'static [(&'static str,&'static str)] = &[
        ("new","إضافات جديدة"), ("movies","أفلام مميزة"), ("top","الأعلى تقييماً"), ("anime","أنمي"),
    ];

    fn list(section:&str,n:u32)->Result<BookPage>{
        entries(&Self::catalog()?,section,None,n)
    }

    fn search(q:&str,n:u32)->Result<BookPage>{
        entries(&Self::catalog()?,"search",Some(q),n)
    }

    fn kind(key:&str)->Result<&'static str>{
        coordinate(key).map(|(kind,_)|kind).ok_or(Failure::InvalidResponse)
    }

    fn details(key:&str,body:&str)->Result<BookDetails>{
        let data=plain(body)?;
        let rows=data.as_array().filter(|v|v.len()<=8192).ok_or(Failure::InvalidResponse)?;
        let mut found=None;
        for row in rows {
            let Some((current,book))=title_row(row) else {continue};
            if current!=key {continue;}
            if found.is_some() {return Err(Failure::Stale);}
            let tags=text(&row["category"],512).unwrap_or_default().split([',','،'])
                .map(str::trim).filter(|s|!s.is_empty() && s.len()<=96)
                .take(32).map(str::to_string).collect();
            found=Some(BookDetails{
                key:book.key,title:book.title,author:None,cover_url:book.cover_url,status:None,
                description:text(&row["description"],8192).map(str::to_owned),genres:tags,
            });
        }
        found.ok_or(Failure::Stale)
    }

    fn episodes(path:&str,body:&str)->Result<Vec<Episode>>{
        episodes_for(path,body)
    }

    fn playable(handle:&str)->bool {
        episode_key(handle).is_some()
    }

    fn load(handle:&str, links:&mut Links)->Result<()> {
        let (kind,show,ep)=episode_key(handle).ok_or(Failure::Permission)?;
        let membership = episodes_for(&format!("{kind}/{show}"),&episode_feed(show)?)?;
        if !membership.iter().any(|entry|entry.target==handle) {return Err(Failure::Stale);}
        let url=format!("{}/api/episode?episodeId={ep}&showId={show}",Self::BASE);
        let row=plain(&web::fetch::<Self>(&url)?)?;
        if !visible(&row) {return Err(Failure::Permission);}
        if !belongs(&row,show) || ["episodeId","episode_id","id"].iter().any(|&k|row.get(k).is_some_and(|v|id(v)!=Some(ep))) {
            return Err(Failure::Stale);
        }
        let direct=text(&row["streamUrl"],4096).ok_or(Failure::Unavailable)?;
        if !omnira_cartoony_public::add::<Self>(links,direct,None)? {return Err(Failure::Unavailable);}
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Feed<Cartoony>>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_sp_or_duplicate_coordinate_is_accepted() {
        assert!(!Cartoony::playable("sp/23/8"));
        assert!(!Cartoony::playable("series/23/08"));
        assert_eq!(episode_key("series/23/8"),Some(("series",23,8)));
        let rows=r#"[{"id":8,"order_id":"7"},{"id":8,"order_id":"1"}]"#;
        assert!(matches!(episodes_for("series/23",rows),Err(Failure::Stale)));
    }

    #[test]
    fn public_catalog_does_not_offer_locked_works() {
        let rows=r#"[{"id":3,"title":"أزرق","category":"أنمي"},{"id":8,"title":"ازرق","locked":true}]"#;
        let list=entries(rows,"search",Some("ازرق"),1).expect("public array");
        assert_eq!(list.books.len(),1);
        assert_eq!(list.books[0].title,"أزرق");
        assert!(matches!(plain(r#"{"encryptedData":"unavailable"}"#),Err(Failure::Permission)));
    }
}
