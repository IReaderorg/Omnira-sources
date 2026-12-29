// SPDX-License-Identifier: Apache-2.0
// Keiyoushi public catalog and release APIs. Stable local work/part identifiers
// preserve the provider IDs without carrying temporary page URLs between calls.
use super::reader_helpers::cover;
use super::*;
use serde_json::{Value,json};
use omnira_source_sdk::simple::encode_query_component as encode;
include!("values.rs");
include!("../mihon_mangathemesia/controls.rs");

pub const RELATED:Option<Related>=None;
pub fn direct()->Option<LinkHandler>{Some(details)}
pub fn filters()->Vec<FilterDef>{
    match SLUG{
        "oriyami"=>vec![choice("sort","Order",&["Default","trending","popularity","latest_updates","rating","followers","chapters","release_date"]),
            choice("has_anime_adaptation","Anime adaptation",&["All","Yes","No"])],
        "sacachispa"=>vec![choice("commissions","Commissions",&["All","Only commissions"])],
        "nuviatoon"=>vec![choice("sort","Order",&["popular","newest"])],
        "mangamelon"=>vec![choice("sort","Order",&["popular","latest"])],
        _=>vec![]
    }
}

// The anonymous form endpoint takes ordinary JSON as a base64 form value.
fn form_data(value:Value)->String{
    const TABLE:&[u8]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out=String::new();
    for chunk in value.to_string().as_bytes().chunks(3){
        let n=(usize::from(chunk[0])<<16)|(usize::from(*chunk.get(1).unwrap_or(&0))<<8)|usize::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4{
            out.push(if i>chunk.len(){'='}else{char::from(TABLE[(n>>(18-i*6))&63])});
        }
    }
    format!("data={}&sessionid=",encode(&out))
}

fn fetch(path:&str,payload:Option<Value>)->Reply<Value>{
    let url=format!("{API}/{path}");
    let approved=origin(&url)?;
    if !ORIGINS.contains(&approved){return Err(DENIED.into());}
    let mut req=if let Some(payload)=payload{
        if SLUG!="mangamelon"{return Err(DENIED.into());}
        let mut req=HostHttpRequest::post(&url,form_data(payload));
        req.headers.insert("Content-Type".into(),"application/x-www-form-urlencoded".into());
        req
    }else{HostHttpRequest::get(&url)};
    req.use_cookies=false;
    let body=response_from(http::request(&req)?,approved)?;
    serde_json::from_str(&body).map_err(|_|INVALID.into())
}

fn labels(value:&Value)->Vec<String>{
    value.as_array().into_iter().flatten().filter_map(|s|scalar(s).or_else(||scalar(&s["name"]))).collect()
}

fn query_id<'a>(v:&'a Value,key:&str)->Reply<&'a str>{
    let href=required(&v["link"])?;
    let (_,query)=href.split_once('?').ok_or(INVALID)?;
    segment(query.split('&').filter_map(|s|s.split_once('=')).find(|(k,_)|*k==key).ok_or(INVALID)?.1)
}

fn work(v:&Value)->Reply<BookItem>{
    let path=match SLUG{
        "nuviatoon"=>format!("comics/{}",id(&v["slug"])?),
        "mangamelon"=>format!("manga/{}",id(&v["id"])?),
        "sacachispa"=>format!("manga/{}/{}",id(&v["id"])?,id(&v["slug"])?),
        "xomanga"=>format!("manga/{}",query_id(v,"id")?),
        "oriyami"=>{
            let prefix=match v["type"].as_str(){Some("Manhwa")=>"manhwa",Some("Manhua")=>"manhua",Some("Digital Comic")=>"digital-comic",_=>"manga"};
            format!("{prefix}/{}",id(&v["slug"])?)
        }
        _=>return Err(UNSUPPORTED.into())
    };
    Ok(BookItem{key:format!("{BASE}/{path}"),title:required(&v["title"])?.into(),author:scalar(&v["author"]),cover_url:poster(v)})
}

fn poster(v:&Value)->Option<String>{
    let raw=["coverUrl","coverThumbUrl","image","cover","cover_url"].iter().find_map(|&s|scalar(&v[s]));
    if SLUG=="sacachispa"{
        let url=absolute("https://cdn.sacachispa.site/",v["cover"].as_str()?).ok()?;
        let host=origin(&url).ok()?;
        return (host==SITE || host=="https://cdn.sacachispa.site").then_some(url);
    }
    cover(BASE,raw)
}

fn work_id(key:&str)->Reply<&str>{
    let (head,rest)=path(key)?.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    if !matches!(head,"comics"|"manga"|"manhwa"|"manhua"|"digital-comic"){return Err(DENIED.into());}
    segment(if SLUG=="sacachispa"{rest.split('/').next().ok_or(INVALID)?}else{rest})
}

fn normalized(title:&str)->String{title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()}

fn exclusives()->Reply<Vec<String>>{
    let raw=get(&format!("{BASE}/our-works"))?;
    let (_,tail)=raw.split_once("myExclusiveWorksTitles").ok_or(INVALID)?;
    let tail=tail.trim_start().strip_prefix('=').ok_or(INVALID)?.trim_start();
    let list=serde_json::Deserializer::from_str(tail).into_iter::<Vec<String>>().next().ok_or(INVALID)?.map_err(|_|INVALID)?;
    Ok(list.iter().map(|s|normalized(s)).filter(|s|!s.is_empty()).collect())
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<BookPage>{
    let term=encode(q);
    let latest=listing=="latest";
    let (data,field,more)=match SLUG{
        "nuviatoon"=>{
            let sort=if latest || field(f,"sort")=="newest"{"newest"}else{"popular"};
            let mut tail=format!("comics?page={n}&pageSize=18&sort={sort}");
            if !term.is_empty(){tail.push_str(&format!("&q={term}"));}
            let data=fetch(&tail,None)?;
            let more=data["meta"]["totalPages"].as_u64().ok_or(INVALID)?>u64::from(n);
            (data,"data",more)
        }
        "oriyami"=>{
            let route=match listing{"latest"=>"recently-updated","popular"=>"popular-list",_=>"browse"};
            let mut path=format!("mangas/{route}/?page={n}&page_size=18");
            if !term.is_empty(){path.push_str(&format!("&q={term}"));}
            match field(f,"sort"){""|"Default"=>(),s=>path.push_str(&format!("&sort={}",encode(s)))}
            match field(f,"has_anime_adaptation"){
                "Yes"=>path.push_str("&has_anime_adaptation=1"),
                "No"=>path.push_str("&has_anime_adaptation=0"),
                _=>()
            }
            let data=fetch(&path,None)?;
            let more=if route=="browse"{!data["next"].is_null()}else{data["has_next"].as_bool().ok_or(INVALID)?};
            (data,"results",more)
        }
        "sacachispa"=>{
            let mut route=if latest{format!("releases?page={n}&limit=100")}
                else if !term.is_empty(){format!("manga/search?q={term}&page={n}&limit=24")}
                else{format!("manga?page={n}&limit=24")};
            if !latest && term.is_empty() && field(f,"commissions")=="Only commissions"{route.push_str("&is_commission=true");}
            let data=fetch(&route,None)?;
            let more=data["pagination"]["pages"].as_u64().ok_or(INVALID)?>u64::from(n);
            (data,"data",more)
        }
        "mangamelon"=>{
            let order=if latest || field(f,"sort")=="latest"{"latest"}else{"popular"};
            let data=fetch("api/manga/list",Some(json!({"search":q,"genre":"","lang":"en","sort":order,
                "includeNsfw":false,"limit":36,"skip":(n-1)*36})))?;
            let more=data["total"].as_u64().filter(|t|*t>0).map_or(array(&data["list"])?.len()==36,|t|t>u64::from(n)*36);
            (data,"list",more)
        }
        "xomanga"=>(fetch("index.json",None)?,"latest",false),
        _=>return Err(UNSUPPORTED.into())
    };
    let exclusive=if SLUG=="xomanga" && listing=="popular"{Some(exclusives()?)}else{None};
    let mut seen=std::collections::BTreeSet::new();
    let mut books=vec![];
    for v in array(&data[field])?{
        let row=if SLUG=="sacachispa" && latest{&v["manga"]}else{v};
        let book=work(row)?;
        if SLUG=="xomanga"{
            let title=normalized(&book.title);
            if !title.contains(&normalized(q)) || exclusive.as_ref().is_some_and(|list|!list.iter().any(|s|title.contains(s))){continue;}
        }
        if seen.insert(book.key.clone()){books.push(book);}
    }
    Ok(BookPage{books,has_next_page:more})
}

fn metadata(key:&str)->Reply<Value>{
    let work=work_id(key)?;
    Ok(match SLUG{
        "sacachispa"=>fetch(&format!("manga/{work}"),None)?["data"].take(),
        "oriyami"=>fetch(&format!("mangas/{work}/"),None)?,
        "nuviatoon"=>fetch(&format!("comics/{work}"),None)?["data"].take(),
        "xomanga"=>fetch(&format!("manga/{work}/details.json"),None)?,
        "mangamelon"=>fetch("api/manga/get",Some(json!({"target":work,"withReviews":false})))?["manga"].take(),
        _=>return Err(UNSUPPORTED.into())
    })
}

pub fn details(key:&str)->Reply<BookDetails>{
    let v=metadata(key)?;
    let author=[labels(&v["mangakas"]),labels(&v["authors"])].concat().join(", ");
    let genres=[labels(&v["genres"]),labels(&v["tags"])].concat();
    Ok(BookDetails{key:key.into(),title:required(&v["title"])?.into(),cover_url:poster(&v),
        author:scalar(&v["author"]).or_else(||scalar(&v["authors"])).or_else(||(!author.is_empty()).then_some(author)),genres,
        description:["description","desc","synopsis"].iter().find_map(|&k|scalar(&v[k])).or_else(||scalar(&v["synopses"][0]["synopsis"])),
        status:scalar(&v["seriesStatus"]).or_else(||scalar(&v["status"]))})
}

fn releases(key:&str)->Reply<Vec<Value>>{
    let work=work_id(key)?;
    let mut rows=vec![];
    match SLUG{
        "mangamelon"=>{
            for skip in [0,1000]{
                let mut result=fetch("api/chapter/list",Some(json!({"target":work,"limit":1000,"skip":skip,"status":0,"pending":"","force":true})))?;
                let list=result["chapters"].as_array_mut().ok_or(INVALID)?;
                let more=list.len()==1000;
                rows.append(list);
                if !more{return Ok(rows);}
            }
            Err(LIMIT.into())
        }
        "sacachispa"=>{
            let id=id(&metadata(key)?["id"])?;
            for n in 1..=4{
                let mut result=fetch(&format!("releases?mangaId={id}&page={n}&limit=500"),None)?;
                rows.append(result["data"].as_array_mut().ok_or(INVALID)?);
                if n>=result["pagination"]["pages"].as_u64().ok_or(INVALID)?{return Ok(rows);}
            }
            Err(LIMIT.into())
        }
        _=>{
            let mut data=metadata(key)?;
            let list=match SLUG{"oriyami"=>"scans","xomanga"=>"chapters_list",_=>"chapters"};
            if SLUG=="nuviatoon" && data[list].is_null(){return Ok(vec![]);}
            Ok(std::mem::take(data[list].as_array_mut().ok_or(INVALID)?))
        }
    }
}

pub fn chapters(key:&str)->Reply<Vec<ChapterRow>>{
    let work=work_id(key)?;
    let mut rows=vec![];
    for c in releases(key)?{
        let release=if SLUG=="sacachispa"{&c["chapter"]}else{&c};
        if SLUG=="sacachispa" && (release["patreonOnly"].as_bool()!=Some(false) || !release["freeAt"].is_null()){continue;}
        if c.get("is_vip").is_some_and(|v|!v.is_null() && v.as_bool()!=Some(false)) || c.get("priceCoins").is_some_and(|v|v.as_u64()!=Some(0)){continue;}
        let number=["number","chapter","seq"].iter().find_map(|&k|scalar(&release[k])).unwrap_or_default();
        let mut title=scalar(&release["title"]).filter(|s|!s.trim().is_empty()).unwrap_or_else(||format!("Chapter {number}"));
        let target=match SLUG{
            "nuviatoon"=>format!("comic-chapters/{}/content",id(&c["id"])?),
            "sacachispa"=>format!("read/{}",id(&c["id"])?),
            "xomanga"=>{
                if query_id(&c,"id")?!=work{return Err(DENIED.into());}
                format!("manga/{work}/chapters/{}.json",query_id(&c,"ch")?)
            }
            "oriyami"=>{
                let kind=id(&c["kind"])?;
                title=format!("{kind} {number}");
                format!("{}/{}-{}",path(key)?.trim_end_matches('/'),kind.to_lowercase(),segment(&number)?)
            }
            "mangamelon"=>format!("chapter/{work}/{}",id(&c["id"])?),
            _=>return Err(UNSUPPORTED.into())
        };
        let mut row=chapter(format!("{BASE}/{target}?work={}",path(key)?),title)?;
        row.number=number.parse().ok();
        row.date_upload=["publishedAt","updated","published_at","created_at","date"].iter().find_map(|&k|c[k].as_str().and_then(|s|utilities::date(s).ok()));
        rows.push(row);
    }
    if matches!(SLUG,"sacachispa"|"mangamelon"){rows.sort_by(|a,b|a.number.unwrap_or_default().total_cmp(&b.number.unwrap_or_default()));}
    else if SLUG!="oriyami"{rows.reverse();}
    Ok(rows)
}

pub fn pages(key:&str)->Reply<Vec<String>>{
    let (url,work)=key.split_once("?work=").ok_or(DENIED)?;
    let series=format!("{BASE}/{work}");
    let name=work_id(&series)?;
    let route=path(url)?;
    let last=segment(route.rsplit('/').next().ok_or(DENIED)?)?;
    let mut list=match SLUG{
        "nuviatoon"=>fetch(route,None)?["data"]["pages"].take(),
        "oriyami"=>{
            let (_,number)=last.split_once('-').ok_or(INVALID)?;
            fetch(&format!("mangas/{name}/chapters/{number}/"),None)?["pages"].take()
        }
        "sacachispa"=>fetch(&format!("releases/{last}/pages"),None)?["data"]["items"].take(),
        "xomanga"=>fetch(route,None)?["images"].take(),
        "mangamelon"=>fetch("api/chapter/get",Some(json!({"target":last,"all":true})))?["chapter"]["pages"].take(),
        _=>return Err(UNSUPPORTED.into())
    };
    let pages=list.as_array_mut().ok_or(INVALID)?;
    if SLUG=="mangamelon"{pages.sort_by_key(|v|v["seq"].as_u64());}
    if SLUG=="nuviatoon"{pages.sort_by_key(|v|v["index"].as_u64());}
    pages.iter().map(|p|{
        let value=match SLUG{"oriyami"=>&p["image_url"],"xomanga"=>p,_=>&p["url"]};
        absolute(BASE,required(value)?)
    }).collect()
}
