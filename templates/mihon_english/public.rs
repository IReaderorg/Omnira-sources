// SPDX-License-Identifier: Apache-2.0
// Anonymous public REST readers derived from the Keiyoushi src/en providers.
use super::reader_helpers::cover;
use super::*;
use serde_json::Value;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("values.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("public_filters.rs");

pub const RELATED:Option<Related>=None;
pub fn direct()->Option<LinkHandler>{Some(work_link)}
pub fn filters()->Vec<FilterDef>{
    match SLUG{
        "inkora"=>vec![choice("sort","Order",&["follows","relevance","updated","rating","created","year","views_7d","views_1mo"]),
            choice("types","Type",&["All","manhwa","manhua","manga","other"]),
            choice("status","Status",&["All","releasing","finished","on_hiatus","discontinued"]),
            choice("demographics","Demographic",&["All","josei","seinen","shoujo","shounen"]),genre_field(true)],
        "paradisescans"|"stonescape"=>static_genres(),
        "luxmanga"=>vec![genre_field(false)],
        "magusmanga"=>vec![choice("sort","Order",&["popular","latest","newest","alphabetical"]),
            choice("order","Direction",&["desc","asc"]),
            choice("status","Status",&["All","Ongoing","Completed","Hiatus","Cancelled","Dropped","Mass released","Coming soon"]),
            choice("type","Type",&["All","Manga","Manhua","Manhwa"]),genre_field(false)],
        "mangade"=>vec![choice("sort","Order",&["newest","oldest","most-viewed","rating","a-z","z-a"]),
            choice("status","Status",&["All","Completed","Releasing","On Hiatus"]),
            choice("category","Type",&["All","manga","one-shot","dounjinshi","manhwa","manhua"]),
            choice("year","Year",&["All","2026","2025","2024","2023","2022","2021","2020","2019"]),
            choice("min","Minimum chapters",&["0","50","100","150","200","250"]),genre_field(true)],
        "kodansha"=>vec![choice("sort","Order",&["popular","recent_series","alphabetical"]),
            choice("release_status","Status",&["All","incomplete","complete"]),
            choice("tags","Tag",&["All","action-and-adventure","animals","arts-and-entertainment","biography","blyaoi","comedy","crafts","drama","fantasy","fiction-and-literature","food","games","glyuri","historical","horror","isekai","lgbtq","made-into-anime","martial-arts","movietv-tie-in","romance","school-life","science-fiction","slice-of-life","sports","supernatural","thriller","videogame-tie-in"])],
        _=>vec![]
    }
}

fn request(route:&str)->Reply<HostHttpResponse>{
    let url=format!("{API}/{route}");
    if !ORIGINS.contains(&origin(&url)?){return Err(DENIED.into());}
    let mut req=HostHttpRequest::get(url);
    req.use_cookies=false;
    http::request(&req)
}

fn parse(res:HostHttpResponse)->Reply<Value>{
    let body=response_from(res,origin(&format!("{API}/"))?)?;
    serde_json::from_str(&body).map_err(|_|INVALID.into())
}

fn api(route:&str)->Reply<Value>{parse(request(route)?)}

fn names(value:&Value)->Vec<String>{
    value.as_array().into_iter().flatten().filter_map(|v|scalar(v).or_else(||scalar(&v["name"])).or_else(||scalar(&v["name_en"]))).collect()
}

fn widest(image:&Value)->Reply<&str>{
    let largest=array(&image["webp"])?.iter().max_by_key(|v|v["width"].as_u64()).ok_or(INVALID)?;
    required(&largest["url"])
}

fn book(v:&Value)->Reply<BookItem>{
    let slug=id(&v[IDENT])?;
    let tail=if SLUG=="mangade"{
        // ID-only entries use an internal work key. The API receives just the PID.
        match v["slug"].as_str().filter(|s|!s.is_empty()){
            Some(value)=>format!("{}-pid{slug}",segment(value)?),
            None=>format!("pid{slug}")
        }
    }else{slug};
    let image=match SLUG{
        "kodansha"=>widest(&v["image"]).ok().map(str::to_owned),
        "tidalscans"=>scalar(&v["cover"]["webp"]),
        _=>scalar(&v[COVER])
    };
    let image=if SLUG=="luxmanga"{
        image.and_then(|s|absolute(API,&s).ok()).filter(|s|origin(s).is_ok_and(|site|ORIGINS.contains(&site)))
    }else{cover(API,image)};
    Ok(BookItem{key:format!("{BASE}/{PREFIX}/{tail}"),title:required(&v[TITLE])?.into(),
        cover_url:image,author:scalar(&v["author"])})
}

fn choose<'a>(f:&'a [FilterValue],key:&str,default:&'a str)->&'a str{
    match field(f,key){""=>default,s=>s}
}

fn add(route:&mut String,k:&str,s:&str){
    if !s.is_empty() && s!="All"{route.push_str(&format!("&{k}={}",encode(s)));}
}

fn listing_route(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<String>{
    let sort=match listing{"popular"=>POPULAR,"latest"=>LATEST_ORDER,_=>choose(f,"sort",DEFAULT_ORDER)};
    let sort=encode(sort);
    let mut route=match (SLUG,listing){
        ("tidalscans","latest")=>"latest.json".into(),
        ("tidalscans",_)=>"series.json".into(),
        ("inkora","latest")=>format!("latest?page={n}"),
        ("inkora",_)=>format!("advanced-search?page={n}&per_page=24&sort={sort}&order=desc"),
        ("paradisescans",_)=>{
            let dir=if sort=="title"{"asc"}else{"desc"};
            format!("series?per_page=12&page={n}&sort={sort}&dir={dir}")
        }
        ("luxmanga","popular")=>"works/most-read?limit=20".into(),
        ("luxmanga","latest")=>"works/latest-updates?limit=24".into(),
        ("luxmanga",_)=>format!("works?limit=24&page={n}"),
        ("stonescape","popular")=>format!("series/popular?page={n}&period=week&contentType=manhwa&limit=24"),
        ("stonescape",_)=>format!("series?page={n}&limit=24&contentType=manhwa"),
        ("mangade",_)=>format!("comics?page={n}&size=20&sort={sort}"),
        ("kodansha",_)=>format!("mangas/v1?sort={sort}&series_types=comic&format=digital&count=24&offset={}",(n-1)*24),
        ("magusmanga",_) if !q.is_empty()=>{
            if q.chars().count()<2{return Err(INVALID.into());}
            format!("v1/series/search?perPage=100&page={n}")
        }
        ("magusmanga",_)=>format!("v1/series?sort={sort}&order={}&page={n}",encode(choose(f,"order","desc"))),
        _=>return Err(UNSUPPORTED.into())
    };
    if listing=="search" && SLUG!="tidalscans"{
        let param=match SLUG{"luxmanga"|"stonescape"=>"search","mangade"=>"name","kodansha"=>"search_string",_=>"q"};
        add(&mut route,param,q);
        query_options(&mut route,n,q,f)?;
    }
    Ok(route)
}

fn tidal_match(v:&Value,term:&str)->bool{
    let matches=|s:&Value|s.as_str().is_some_and(|s|s.to_lowercase().contains(term));
    matches(&v["title"]) || v["altTitles"].as_array().into_iter().flatten().any(|a|matches(&a["text"]))
        || v["creators"].as_array().into_iter().flatten().any(|a|matches(&a["name"])||matches(&a["native"]))
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<BookPage>{
    if SLUG=="magusmanga" && q.trim().chars().count()==1{return Ok(BookPage{books:vec![],has_next_page:false});}
    let mut result=api(&listing_route(listing,q.trim(),n,f)?)?;
    let data=if SLUG=="mangade"{&mut result["data"]}else{&mut result};
    let number=u64::from(n);
    let latest=listing=="latest";
    let (field,more)=match SLUG{
        "inkora"=>("results",data["hasNextPage"].as_bool().ok_or(INVALID)?),
        "tidalscans" if latest=>("chapters",false),
        "tidalscans"=>("series",false),
        "paradisescans"=>("data",data["meta"]["last_page"].as_u64().unwrap_or(1)>number),
        "stonescape"=>("data",data["pagination"]["totalPages"].as_u64().unwrap_or(1)>number),
        "luxmanga"=>("data",data["meta"]["total_pages"].as_u64().unwrap_or(1)>number),
        "magusmanga"=>("data",data["next"].as_u64().is_some_and(|p|p>number)),
        "mangade"=>("list",data["totalPage"].as_u64().ok_or(INVALID)?>number),
        "kodansha"=>("mangas",required(&data["total_count"])?.parse::<u64>().map_err(|_|INVALID)?>number*24),
        _=>return Err(UNSUPPORTED.into())
    };
    let entries=data[field].as_array_mut().ok_or(INVALID)?;
    if SLUG=="tidalscans" && listing=="popular"{entries.sort_by_cached_key(|v|std::cmp::Reverse(scalar(&v["updated"])));}
    let mut seen=std::collections::BTreeSet::new();
    let mut books=vec![];
    let query=q.to_lowercase();
    for v in entries{
        let row=if SLUG=="tidalscans" && latest{&v["series"]}else{&*v};
        if SLUG=="tidalscans" && !query.is_empty() && !tidal_match(row,&query){continue;}
        if row["type"]=="NOVEL"{continue;}
        let item=book(row)?;
        if seen.insert(item.key.clone()){books.push(item);}
    }
    Ok(BookPage{books,has_next_page:more})
}

fn series(key:&str)->Reply<&str>{
    let (head,s)=path(key)?.trim_end_matches('/').rsplit_once('/').ok_or(DENIED)?;
    if head!=PREFIX{return Err(DENIED.into());}
    if SLUG=="mangade"{
        segment(s.rsplit_once("-pid").map(|p|p.1).or_else(||s.strip_prefix("pid")).ok_or(DENIED)?)
    }else{segment(s)}
}

fn metadata(name:&str)->Reply<Value>{
    let route=match SLUG{
        "inkora"=>format!("info/{name}"),
        "tidalscans"=>format!("series/{name}.json"),
        "paradisescans"=>format!("series/{name}"),
        "luxmanga"=>format!("works/{name}"),
        "magusmanga"=>format!("v1/series/{name}"),
        "stonescape"=>format!("series/by-slug/{name}"),
        "mangade"=>return Ok(api(&format!("comics/{name}/view"))?["data"].take()),
        "kodansha"=>format!("manga/slug/{name}/v0"),
        _=>return Err(UNSUPPORTED.into())
    };
    let row=api(&route)?;
    if row["type"]=="NOVEL"{return Err(UNSUPPORTED.into());}
    Ok(row)
}

pub fn details(key:&str)->Reply<BookDetails>{
    let name=series(key)?;
    let v=metadata(name)?;
    let item=book(&v)?;
    let mut genres=names(&v["genres"]);
    genres.extend(names(&v["tags"]));
    if let Some(s)=v["genre_names"].as_str(){genres.extend(s.split(',').map(|s|s.trim().to_owned()).filter(|s|!s.is_empty()));}
    if SLUG=="luxmanga"{
        genres.extend(names(&api(&format!("works/{name}/genres"))?["data"]));
        genres.extend(names(&api(&format!("works/{name}/metadata"))?["tags"]));
    }
    let authors=[names(&v["authors"]),names(&v["creators"])].concat().join(", ");
    let status=scalar(&v["publicationStatus"]).or_else(||scalar(&v["status"]))
        .or_else(||v["is_complete"].as_bool().map(|done|if done{"Completed".into()}else{"Ongoing".into()}));
    let description=["description","synopsis","short_description"].iter().find_map(|&field|scalar(&v[field]));
    let key=if SLUG=="mangade"{
        if series(&item.key)?!=name{return Err(DENIED.into());}
        key.to_owned()
    }else{item.key};
    Ok(BookDetails{key,title:item.title,cover_url:item.cover_url,
        author:item.author.or_else(||(!authors.is_empty()).then_some(authors)),genres,status,description})
}

fn installments(name:&str)->Reply<Vec<Value>>{
    let mut rows=vec![];
    let mut tail=String::new();
    for n in 1..=10{
        let mut chunk=if SLUG=="luxmanga"{api(&format!("works/{name}/chapters?page={n}&limit=100&order=desc"))?}
            else{api(&format!("v2/series/{name}/chapters?limit=100{tail}"))?};
        rows.append(chunk["data"].as_array_mut().ok_or(INVALID)?);
        if SLUG=="luxmanga"{
            if chunk["meta"]["total_pages"].as_u64().ok_or(INVALID)?<=n{return Ok(rows);}
        }else if let Some(cursor)=chunk["nextCursor"].as_str().filter(|s|!s.is_empty()){
            tail=format!("&cursor={}",encode(cursor));
        }else{return Ok(rows);}
    }
    Err(LIMIT.into())
}

fn open_window(c:&Value,now:i64)->bool{
    if c.get("is_upcoming").is_some_and(|v|v.as_bool()!=Some(false)){return false;}
    let date=|field:&str|c[field].as_str().and_then(|s|utilities::date(s).ok());
    date("free_published_date").is_some_and(|d|d>0 && d<=now)
        && (c["free_unpublished_date"].is_null() || date("free_unpublished_date").is_some_and(|d|d>now))
}

fn kodansha(name:&str,key:&str)->Reply<Vec<ChapterRow>>{
    let uuid=id(&metadata(name)?["uuid"])?;
    let volumes=api(&format!("mangas/{uuid}/volumes/v0"))?;
    let mut labels=std::collections::BTreeMap::new();
    for v in array(&volumes["volumes"])?{labels.insert(required(&v["uuid"])?,required(&v["label"])?);}
    let res=request(&format!("mangas/{uuid}/chapters/v4?order=ascending&count=1000"))?;
    let now=res.headers.iter().find(|(k,_)|k.eq_ignore_ascii_case("date")).and_then(|(_,s)|utilities::date(s).ok());
    let data=parse(res)?;
    let now=now.ok_or(DENIED)?;
    let mut rows=vec![];
    for c in array(&data["chapters"])?{
        if !open_window(c,now){continue;}
        let v=c["volume_uuid"].as_str().and_then(|s|labels.get(s).copied());
        let label=required(&c["label"])?;
        let mut title=v.map(|s|format!("Vol. {s} ")).unwrap_or_default();
        title.push_str(&format!("Ch. {label}"));
        if let Some(s)=c["title"].as_str().filter(|s|!s.is_empty()){title.push_str(&format!(" - {s}"));}
        let mut row=chapter(format!("{BASE}/chapters/{}?work={}",id(&c["uuid"])?,path(key)?),title)?;
        row.volume=v.and_then(|s|s.parse().ok());
        row.number=label.parse().ok();
        row.date_upload=c["release_date"].as_str().and_then(|s|utilities::date(s).ok());
        rows.push(row);
    }
    Ok(rows)
}

fn chapter_data(name:&str)->Reply<Vec<Value>>{
    let mut v=match SLUG{
        "magusmanga"|"luxmanga"=>return installments(name),
        "stonescape"=>api(&format!("series/by-slug/{name}/chapters"))?["chapters"].take(),
        "paradisescans"=>api(&format!("series/{name}/chapters"))?,
        "tidalscans"=>metadata(name)?["chapterList"].take(),
        "mangade"=>metadata(name)?["news_chapters"].take(),
        "inkora"=>metadata(name)?["chapters"].take(),
        _=>return Err(UNSUPPORTED.into())
    };
    let entries=std::mem::take(v.as_array_mut().ok_or(INVALID)?);
    if SLUG!="inkora"{return Ok(entries);}
    let mut rows=vec![];
    for mut c in entries{
        let versions=c["versions"].take();
        rows.push(c);
        if let Value::Array(mut group)=versions{rows.append(&mut group);}
    }
    Ok(rows)
}

fn available(c:&Value)->bool{
    match SLUG{
        "paradisescans"=>(c["price"].is_null() || c["price"].as_i64()==Some(0))
            && ["is_premium","early_access","early_locked"].iter().all(|&k|c.get(k).is_none_or(|v|v.as_bool()==Some(false))),
        "luxmanga"=>c["coins"].as_u64()==Some(0),
        "magusmanga"=>c["requiresPurchase"].as_bool()==Some(false),
        _=>true
    }
}

pub fn chapters(key:&str)->Reply<Vec<ChapterRow>>{
    let name=series(key)?;
    if SLUG=="kodansha"{return kodansha(name,key);}
    let mut rows=vec![];
    let mut seen=std::collections::BTreeSet::new();
    for c in chapter_data(name)?{
        if !available(&c){continue;}
        let number=["chapter_number","chapterNumber","number"].iter().find_map(|&k|scalar(&c[k])).unwrap_or_default();
        let cid=id(&c[match SLUG{"tidalscans"=>"number","magusmanga"=>"slug","stonescape"=>"chapterId",_=>"id"}])?;
        if !seen.insert(cid.clone()){continue;}
        let route=match SLUG{
            "inkora"=>format!("manhwa/{name}/read/{cid}"),
            "tidalscans"=>format!("series/{name}/chapter-{}",cid.replace('.',"-")),
            "luxmanga"=>format!("reader/{cid}"),
            "magusmanga"=>format!("series/{name}/{cid}"),
            "paradisescans" if !number.is_empty()=>format!("series/{name}/chapter/{}",segment(&number)?),
            "mangade"=>format!("chapters/{cid}/view"),
            _=>format!("chapters/{cid}/pages")
        };
        let mut title=scalar(&c["title"]).or_else(||scalar(&c["name"])).unwrap_or_default();
        if !number.is_empty() && !title.to_lowercase().starts_with("chapter"){
            title=if title.is_empty() || title==number{format!("Chapter {number}")}else{format!("Chapter {number} - {title}")};
        }
        if title.is_empty(){title="Chapter".into();}
        let mut row=chapter(format!("{BASE}/{route}?work={}",path(key)?),title)?;
        row.number=number.parse().ok();
        row.date_upload=["created_at","createdAt","published_date","published","releaseDate"].iter()
            .find_map(|&k|c[k].as_str().and_then(|s|utilities::date(s).ok()));
        let groups=names(&c["groups"]).join(", ");
        row.scanlator=scalar(&c["scanGroup"]["name"]).or_else(||(!groups.is_empty()).then_some(groups));
        rows.push(row);
    }
    if SLUG=="paradisescans"{
        rows.sort_by(|a,b|a.number.unwrap_or_default().total_cmp(&b.number.unwrap_or_default()));
    }else if SLUG!="stonescape"{rows.reverse();}
    Ok(rows)
}

fn filename_number(url:&str)->Option<u32>{
    let file=url.split('?').next()?.rsplit('/').next()?;
    let file=file.strip_prefix("page-").unwrap_or(file);
    let end=file.find(['.','_'])?;
    if end>6{return None;}
    file[..end].parse().ok()
}

fn chapter_images(name:&str,route:&str)->Reply<Value>{
    let cid=segment(route.rsplit('/').next().ok_or(INVALID)?)?;
    Ok(match SLUG{
        "inkora"=>api(&format!("read/{cid}"))?["pages"].take(),
        "kodansha"=>api(&format!("chapters/{cid}/pages/v1"))?["data"]["pages"].take(),
        "tidalscans"=>{
            let n=cid.strip_prefix("chapter-").ok_or(INVALID)?.replace('-',".");
            api(&format!("series/{name}/chapters/{n}.json"))?["images"].take()
        }
        "magusmanga"=>api(&format!("v1/series/{name}/chapters/{cid}"))?["images"].take(),
        "luxmanga"=>api(&format!("chapters/{cid}"))?["images"].take(),
        "stonescape"=>{
            let mut data=api(route)?;
            if data["pages"].as_array().is_some_and(|a|!a.is_empty()){data["pages"].take()}else{data["images"].take()}
        }
        "mangade"=>api(route)?["data"]["chapter_images"].take(),
        "paradisescans" if route.starts_with("series/")=>{
            let list=chapter_data(name)?;
            let c=list.iter().find(|c|available(c) && scalar(&c["number"]).as_deref()==Some(cid)).ok_or(DENIED)?;
            api(&format!("chapters/{}/pages",id(&c["id"])?))?
        }
        "paradisescans"=>api(route)?,
        _=>return Err(UNSUPPORTED.into())
    })
}

pub fn pages(key:&str)->Reply<Vec<String>>{
    let (url,work)=key.split_once("?work=").ok_or(DENIED)?;
    let book=format!("{BASE}/{work}");
    let mut payload=chapter_images(series(&book)?,path(url)?)?;
    let entries=payload.as_array_mut().ok_or(INVALID)?;
    let sort=match SLUG{"inkora"=>"page","stonescape"=>"pageNumber","magusmanga"=>"order","paradisescans"=>"page_number",_=>""};
    if !sort.is_empty(){
        entries.sort_by_key(|p|p[sort].as_u64().unwrap_or(0));
    }
    let mut pages=vec![];
    for v in entries{
        let src=match SLUG{
            "inkora"=>required(&v["img"])?,
            "paradisescans"=>required(&v["image_url"])?,
            "mangade"=>required(&v["image"])?,
            "magusmanga"|"stonescape"=>required(&v["url"])?,
            "luxmanga"=>required(v)?,
            "kodansha"=>widest(&v["image"])?,
            "tidalscans"=>{
                let options=v["src"]["webp"].as_object().ok_or(INVALID)?;
                let (_,best)=options.iter().filter_map(|(s,v)|Some((s.parse::<u32>().ok()?,v))).max_by_key(|p|p.0).ok_or(INVALID)?;
                required(best)?
            }
            _=>return Err(UNSUPPORTED.into())
        };
        pages.push(absolute(if SLUG=="luxmanga"{API}else{BASE},src)?);
    }
    if SLUG=="magusmanga" && pages.iter().all(|p|filename_number(p).is_some()){
        pages.sort_by_key(|p|filename_number(p));
    }
    Ok(pages)
}
