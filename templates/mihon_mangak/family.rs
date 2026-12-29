// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaKSource.kt, Dto.kt, Filters.kt and ToonTop.kt.
use super::*;
include!("../mihon_mangathemesia/catalog_filters.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use serde_json::Value;

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![choice("sort","Sort",&["Any","popular","latest","newest","rating","views_today","views_7days","views_30days","views","bookmarks","comments","reviews","chapters"]),
        choice("content_rating","Content rating",&["Any","safe","suggestive","erotica","pornographic"]),
        choice("status","Status",&["Any","ongoing","completed"]),
        choice("type","Type",&["Any","manga","manhwa","manhua"]),
        choice("format","Format",&["Any","oneshot","adaptation"]),
        choice("demographic","Demographics",&["Any","shounen,seinen","shoujo,josei","shounen","shoujo","seinen","josei"]),
        input("author","Author"),input("tag","Tag"),input("min_ch","Min chapters"),input("max_ch","Max chapters")];
    defs.extend(catalog_fields("genres","Include genre",3));
    defs.extend(catalog_fields("exclude","Exclude genre",3));
    defs
}

fn public_genres() -> Reply<Catalog> {
    let body=response_from(http::get(format!("{API}/genres"))?,API)?;
    let data:Value=serde_json::from_str(&body).map_err(|_|INVALID)?;
    let options:Catalog=data["data"]["items"].as_array().ok_or(INVALID)?.iter().take(256)
        .map(|item|Ok((string(&item["name"])?.into(),component(&item["slug"])?.into())))
        .collect::<Reply<_>>()?;
    remember(&options);
    Ok(options)
}

fn api(route: &str) -> Reply<Value> {
    let body=response_from(http::get(format!("{API}/titles/{route}"))?,API)?;
    let mut data: Value=serde_json::from_str(&body).map_err(|_|INVALID)?;
    if data["data"].is_null() { return Err(INVALID.into()); }
    Ok(data["data"].take())
}

fn string(value: &Value) -> Reply<&str> {
    value.as_str().filter(|s|!s.is_empty()).ok_or_else(||INVALID.into())
}

fn component(value: &Value) -> Reply<&str> {
    let s=string(value)?;
    if s.contains(['/',':','?','#','\\']) || matches!(s,"."|"..") { return Err(INVALID.into()); }
    Ok(s)
}

fn work_slug(key:&str) -> Reply<&str> {
    let route=path(key)?.trim_end_matches('/');
    match route.strip_prefix("titles/") {
        Some(slug)=>slug.split_once('-').map(|(_,s)|s).filter(|s|!s.is_empty() && !s.contains('/')).ok_or_else(||DENIED.into()),
        None if !route.is_empty() && !route.contains('/')=>Ok(route),
        _=>Err(DENIED.into()),
    }
}

fn series_key(item: &Value) -> Reply<String> { Ok(format!("{BASE}/{}",component(&item["slug"])?)) }

fn slug(text: &str) -> String {
    let cleaned:String=text.to_lowercase().chars().filter(|c|c.is_ascii_alphanumeric() || c.is_whitespace() || *c=='-').collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut args=vec![];
    if listing!="search" { args.push(if listing=="latest" { "sort=latest".into() } else { "sort=views_today".into() }); }
    args.push(format!("page={n}&limit=24"));
    if !q.is_empty() { args.push(format!("q={}",encode(&q.chars().take(50).collect::<String>()))); }
    for name in ["sort","content_rating","status","type","demographic","format","tag","author","min_ch","max_ch"] {
        let v=field(f,name);
        if matches!(v,""|"Any") || (name=="sort" && listing!="search")
            || (name=="tag" && SLUG=="toonilyme" && !q.is_empty()) { continue; }
        let value=if matches!(name,"tag"|"author") { slug(v) } else { v.to_owned() };
        args.push(format!("{name}={}",encode(&value)));
    }
    let include=selections(f,"genres");
    let exclude=selections(f,"exclude");
    if !include.is_empty() || !exclude.is_empty() {
        let options=public_genres()?;
        for (key,values) in [("genres",include),("exclude",exclude)] {
            if !values.is_empty() {args.push(format!("{key}={}",encode(&wire_values(&values,&options)?.join(","))));}
        }
    }
    let data=api(&format!("search?{}",args.join("&")))?;
    let mut books=vec![];
    for row in data["items"].as_array().ok_or(INVALID)? {
        books.push(BookItem {key:series_key(row)?,title:string(&row["name"])?.into(),author:None,
            cover_url:cover(BASE,row["cover"].as_str().map(str::to_owned))});
    }
    Ok(BookPage {books,has_next_page:data["pagination"]["has_next"].as_bool().ok_or(INVALID)?})
}

fn initial(doc: &Node, name: &str) -> Reply<Value> {
    let raw=first(doc,"script#__NEXT_DATA__")?.outer_html();
    let json=raw.split_once('>').and_then(|(_,s)|s.rsplit_once("</script>")).ok_or(INVALID)?.0;
    let mut data:Value=serde_json::from_str(json).map_err(|_|INVALID)?;
    let item=data["props"]["pageProps"][name].take();
    if !item.is_object() { return Err(INVALID.into()); }
    Ok(item)
}

fn names(row: &Value) -> Vec<String> {
    row.as_array().into_iter().flatten().filter_map(|v|v["name"].as_str().map(str::to_owned)).collect()
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc=document(key)?;
    let item=initial(&doc,"initialManga")?;
    if component(&item["slug"])?!=work_slug(key)? { return Err(DENIED.into()); }
    let mut genres=names(&item["genres"]);
    for name in ["demographics","formats"] { genres.extend(names(&item[name])); }
    if genres.is_empty() && SLUG=="toonilyme" { genres=labels(&doc,"a[href^='/genres/']")?; }
    let author=names(&item["authors"]).join(", ");
    Ok(BookDetails {key:key.into(),title:string(&item["name"])?.into(),author:(!author.is_empty()).then_some(author),genres,
        status:item["status"].as_str().map(str::to_owned),description:item["summary"].as_str().map(str::to_owned),
        cover_url:cover(key,item["cover"].as_str().map(str::to_owned))})
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterItem>> {
    let item=initial(&document(key)?,"initialManga")?;
    if component(&item["slug"])?!=work_slug(key)? { return Err(DENIED.into()); }
    let id=component(&item["id"])?;
    // The Android implementation adds a wall-clock cache buster. Use the provider's cached response.
    let data=api(&format!("{id}/chapters"))?;
    data["chapters"].as_array().ok_or(INVALID)?.iter().rev().map(|row| {
        let mut c=chapter(format!("{BASE}/{}/{}",work_slug(key)?,component(&row["slug"])?),string(&row["name"])?.into())?;
        c.date_upload=row["updated_at"].as_str().and_then(|v|utilities::date(v).ok());
        Ok(c)
    }).collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let data=initial(&document(key)?,"initialChapter")?;
    if let Some(images)=data["images"].as_array().filter(|a|!a.is_empty()) {
        return images.iter().map(|v|absolute(key,string(v)?)).collect();
    }
    data["pages"].as_array().ok_or(INVALID)?.iter().map(|p|absolute(key,string(&p["url"])?)).collect()
}
