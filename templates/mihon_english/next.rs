// SPDX-License-Identifier: Apache-2.0
// Public catalogs and readers ported from the corresponding Keiyoushi src/en modules.
use super::reader_helpers::cover;
use super::*;
use serde_json::Value;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("values.rs");
include!("flight.rs");
include!("next_reader.rs");
include!("next_uploads.rs");
include!("../mihon_mangathemesia/controls.rs");

pub const RELATED:Option<Related>=if HAS_RELATED {Some(related)}else{None};
pub fn direct()->Option<LinkHandler>{Some(details)}
pub fn filters()->Vec<FilterDef>{
    const GENRES:&[&str]=&["All","action","adult","adventure","comedy","drama","fantasy","gender-bender","harem","historical","horror","josei","martial-arts","mature","mystery","psychological","romance","school-life","seinen","shoujo","shounen","shounen-ai","slice-of-life","smut","sports","supernatural","tragedy","yaoi"];
    match SLUG{
        "asuratoons"=>vec![
            choice("sort","Order",&["popular","latest","newest","rating","alphabetical","chapters"]),
            choice("status","Status",&["All","Ongoing","Completed","cancelled"]),
            choice("genre","Genre",&["All","Action","Adventure","Boys' Love","Comedy","Drama","Erotica","Fantasy","Girls' Love","Harem","Historical","Horror","Mystery","Office Workers","Psychological","Raw","Romance","School Life","Sports","Supernatural","Thriller"])],
        "baetoon"=>vec![choice("sort","Order",&["most-view","recent-add","lastest-updates","top-rates","a-z"]),
            FilterDef::Text{id:"author".into(),label:"Author".into()},FilterDef::Text{id:"keywords".into(),label:"Keyword".into()},
            FilterDef::Text{id:"genre".into(),label:"Genre name".into()}],
        "desirescans"=>vec![choice("sort","Order",&["popular","updated","views","longest","trending","rating","newest"]),
            choice("type","Type",&["All","manhwa","manhua","manga"]),
            choice("status","Status",&["All","ongoing","completed","hiatus","dropped"]),
            choice("genre","Genre",GENRES),choice("exgenre","Exclude genre",GENRES)],
        "nexcomic"=>vec![choice("sort","Order",&["viewed","newest"]),
            choice("type","Type",&["All","Manga","Manhwa","Manhua","Webtoon","Novel","Doujinshi","Other"]),
            choice("status","Status",&["All","Ongoing","Completed"]),
            FilterDef::Text{id:"genres".into(),label:"Include all genres (comma-separated names)".into()},
            FilterDef::Text{id:"exclude".into(),label:"Exclude genres (comma-separated names)".into()}],
        "teamshadowi"=>vec![choice("sort","Order",&["rating","created","views","title"]),
            choice("genre","Genre",&["all","action","adventure","comedy","drama","ecchi","fantasy","isekai","romance"])],
        "iromanga"=>vec![choice("sort","Order",&["Default","title","year"]),choice("type","Type",&["All","Manga","Manhwa","Manhua"]),
            choice("status","Status",&["All","Ongoing","Completed","Hiatus","Cancelled","Announced"]),
            FilterDef::Text{id:"genre".into(),label:"Genre name (empty search only)".into()}],
        _=>vec![]
    }
}

fn json(url:&str)->Reply<Value>{
    serde_json::from_str(&get(url)?).map_err(|_|INVALID.into())
}

fn item(v:&Value)->Reply<BookItem>{
    let mut image=scalar(&v[COVER]);
    if SLUG=="nexcomic"{image=scalar(&v["avatar"]["url"]);}
    if SLUG=="iromanga"{image=image.map(|s|format!("{}-600.webp",s.trim_end_matches(".webp")));}
    Ok(BookItem{key:format!("{BASE}/{PREFIX}/{}",id(&v[IDENT])?),
        title:required(&v["title"])?.into(),author:scalar(&v["author"]),cover_url:cover(BASE,image)})
}

fn options(url:&mut String,f:&[FilterValue],keys:&[&str]){
    for key in keys{
        let s=field(f,key);
        if !matches!(s,"All"|"Default"|""){url.push_str(&format!("&{key}={}",encode(s)));}
    }
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<BookPage>{
    let search=listing=="search";
    if n>1 && ((SLUG=="teamshadowi" && !q.trim().is_empty()) || matches!(SLUG,"revivalscans"|"nexcomic")
        || (SLUG=="iromanga" && (!q.trim().is_empty() || listing=="latest"))){
        return Ok(BookPage{books:vec![],has_next_page:false});
    }
    let term=encode(q.trim());
    let selected=field(f,"sort");
    let order=if search && !selected.is_empty(){selected}else if listing=="latest"{RECENT}else{POPULAR};
    let sort=encode(order);
    let (result,property,more)=match SLUG{
        "asuratoons"=>{
            let mut url=format!("{BASE}/browse?page={n}&sort={sort}");
            if !term.is_empty(){url=format!("{BASE}/search?q={term}&page={n}");}
            else{options(&mut url,f,&["status","genre"]);}
            let v=next_data(&url,&["/manga","/totalPages"])?;
            let more=has_more(&v["totalPages"],n)?;
            (v,"manga",more)
        }
        "baetoon"=>{
            let mut url=format!("{BASE}/api/titles/search?sort={sort}&page={n}&limit=24");
            if !term.is_empty(){url.push_str(&format!("&text={term}"));}
            // Text filters may contain literal choice labels like "All".
            for key in ["author","keywords"]{
                let value=field(f,key);
                if !value.is_empty(){url.push_str(&format!("&{key}={}",encode(value)));}
            }
            let name=field(f,"genre");
            if search && !name.is_empty(){
                let data=next_data(&format!("{BASE}/advanced-search"),&["/initialGenres"])?;
                let tag=array(&data["initialGenres"])?.iter().filter_map(Value::as_str)
                    .find(|s|s.eq_ignore_ascii_case(name)).ok_or(INVALID)?;
                url.push_str(&format!("&tag={}",encode(tag)));
            }
            let v=json(&url)?;
            let more=has_more(&v["pagination"]["totalPages"],n)?;
            (v,"data",more)
        }
        "desirescans"=>{
            let mut url=format!("{BASE}/api/series?page={n}&limit=24&contentMode=comics&sort={sort}");
            if !term.is_empty(){url.push_str(&format!("&q={term}"));}
            options(&mut url,f,&["type","status","genre","exgenre"]);
            let v=json(&url)?;
            let more=v["meta"]["hasMore"].as_bool().ok_or(INVALID)?;
            (v,"data",more)
        }
        "teamshadowi" if !term.is_empty()=>(json(&format!("{BASE}/api/search?q={term}"))?,"series",false),
        "teamshadowi"=>{
            let genre=match field(f,"genre"){""=>"all",s=>s};
            let url=format!("{BASE}/api/series/popular?timePeriod=all&genre={}&sortBy={sort}&offset={}&limit=20",encode(genre),(n-1)*20);
            let v=json(&url)?;
            let more=v["hasMore"].as_bool().ok_or(INVALID)?;
            (v,"data",more)
        }
        "nexcomic"=>{
            let mut v=json(&format!("{BASE}/api/local/series"))?;
            if order=="viewed"{
                let top=json(&format!("{BASE}/api/local/popular?limit=100&period=all"))?;
                let ranks:std::collections::BTreeMap<_,_>=array(&top["data"])?.iter().enumerate()
                    .filter_map(|(i,r)|Some((r["slug"].as_str()?,i))).collect();
                v["data"].as_array_mut().ok_or(INVALID)?.sort_by_key(|r|ranks.get(r["slug"].as_str().unwrap_or("")).copied().unwrap_or(usize::MAX));
            }
            (v,"data",false)
        }
        "revivalscans"=>(next_data(&format!("{BASE}/series"),&["/series"])?, "series",false),
        "iromanga" if !term.is_empty()=>(json(&format!("{BASE}/api/search?q={term}&limit=100"))?,"",false),
        "iromanga" if listing=="latest"=>(json(&format!("{BASE}/api/latest?limit=100"))?,"",false),
        "iromanga"=>{
            let mut url=format!("{BASE}/api/browse?limit=100&page={n}");
            options(&mut url,f,&["sort","type","status"]);
            let name=field(f,"genre");
            if search && !name.is_empty(){
                let options=json(&format!("{BASE}/api/genres"))?;
                let genre=array(&options)?.iter().find(|v|v["name"].as_str().is_some_and(|s|s.eq_ignore_ascii_case(name))).ok_or(INVALID)?;
                url.push_str(&format!("&genre={}",encode(&id(&genre["slug"])?)));
            }
            let v=json(&url)?;
            let more=v["hasNext"].as_bool().ok_or(INVALID)?;
            (v,"items",more)
        }
        _=>return Err(UNSUPPORTED.into())
    };
    let mut books=vec![];
    let query=q.trim().to_lowercase();
    for v in array(if property.is_empty(){&result}else{&result[property]})?{
        if matches!(SLUG,"revivalscans"|"nexcomic") && !query.is_empty()
            && !std::iter::once(&v["title"]).chain(v["alternativeTitles"].as_array().into_iter().flatten())
                .any(|s|s.as_str().is_some_and(|s|s.to_lowercase().contains(&query))){continue;}
        if SLUG=="nexcomic" && ["type","status"].iter().any(|&k|!matches!(field(f,k),""|"All") && v[k]!=field(f,k)){continue;}
        if SLUG=="nexcomic" && search {
            let contains=|wanted:&str|v["genres"].as_array().into_iter().flatten()
                .filter_map(Value::as_str).any(|g|g.eq_ignore_ascii_case(wanted.trim()));
            if !field(f,"genres").split(',').filter(|s|!s.trim().is_empty()).all(contains)
                || field(f,"exclude").split(',').filter(|s|!s.trim().is_empty()).any(contains){continue;}
        }
        books.push(item(v)?);
    }
    Ok(BookPage{books,has_next_page:more})
}

fn slug(key:&str)->Reply<&str>{
    let (base,tail)=path(key)?.trim_end_matches('/').rsplit_once('/').ok_or(INVALID)?;
    if base!=PREFIX{return Err(DENIED.into());}
    segment(tail)
}

fn catalog(key:&str)->Reply<Value>{
    let name=slug(key)?;
    let data=match SLUG{
        "iromanga"=>json(&format!("{BASE}/api/series/{name}")),
        "nexcomic"=>next_data(&format!("{key}.rsc"),&["/series","/chapters"]),
        "teamshadowi"=>next_data(key,&["/series/title","/chapters"]),
        "asuratoons"=>Ok(next_data(key,&["/manga/chapters"])?["manga"].take()),
        "revivalscans"=>Ok(next_data(key,&["/manhwa/title"])?["manhwa"].take()),
        "baetoon"=>next_data(&format!("{key}?_rsc"),&["/title","/chapters","/id"]),
        "desirescans"=>next_data(key,&["/series/title","/chapters","/totalPages"]),
        _=>return Err(UNSUPPORTED.into())
    }?;
    if matches!(SLUG,"asuratoons"|"baetoon") && data[IDENT]!=name
        || SLUG=="teamshadowi" && data["series"].get(IDENT).is_some_and(|s|s!=name){
        return Err(DENIED.into());
    }
    check_series(&data,name)?;
    Ok(data)
}

fn related(key:&str)->Reply<Vec<BookItem>>{
    slug(key)?;
    let list=if SLUG=="iromanga"{next_data(key,&["/slug","/related"])?["related"].take()}else{catalog(key)?["recommendations"].take()};
    if list.is_null(){return Ok(vec![]);}
    array(&list)?.iter().map(item).collect()
}

fn labels(v:&Value)->Vec<String>{
    v.as_array().into_iter().flatten().filter_map(|s|scalar(s).or_else(||scalar(&s["name"]))).collect()
}

pub fn details(key:&str)->Reply<BookDetails>{
    let name=slug(key)?;
    let doc=catalog(key)?;
    let row=match SLUG{
        "nexcomic"=>array(&doc["series"])?.iter().find(|v|v["slug"]==name).ok_or(INVALID)?,
        "teamshadowi"|"desirescans"=>&doc["series"],
        _=>&doc
    };
    let mut genres=labels(&row["genres"]);
    for k in ["tags","keywords"]{genres.extend(labels(&row[k]));}
    genres.extend(scalar(&row["type"]));
    let names=labels(&row["authors"]).join(", ");
    let author=scalar(&row["author"]).or_else(||(!names.is_empty()).then_some(names)).or_else(||scalar(&row["artist"]));
    let image=if matches!(SLUG,"iromanga"|"nexcomic"){item(row)?.cover_url}else{cover(BASE,scalar(&row[COVER]))};
    Ok(BookDetails{key:key.into(),title:required(&row["title"])?.into(),author,cover_url:image,genres,
        description:scalar(&row["description"]).or_else(||scalar(&row["synopsis"])),status:scalar(&row["status"])})
}

fn denied(v:&Value,field:&str)->bool{
    v.get(field).is_some_and(|v|v.as_bool()!=Some(false))
}

fn upload(v:&Value)->Option<i64>{
    ["publishedAt","createdAt","created_at","releaseDate","datetime"].into_iter()
        .find_map(|k|v[k].as_str().and_then(|s|utilities::date(s).ok()))
}

pub fn chapters(key:&str)->Reply<Vec<ChapterRow>>{
    let name=slug(key)?;
    let mut data=catalog(key)?;
    let field=if SLUG=="iromanga"{"chapterList"}else{"chapters"};
    if SLUG=="revivalscans" && data[field].is_null(){return Ok(vec![]);}
    let mut chapters=std::mem::take(data[field].as_array_mut().ok_or(INVALID)?);
    if SLUG=="desirescans"{
        let total=data["totalPages"].as_u64().ok_or(INVALID)?;
        if total>10{return Err(LIMIT.into());}
        for page in 2..=total{
            let mut more=next_data(&format!("{key}?page={page}"),&["/series","/chapters","/totalPages"])?;
            check_series(&more,name)?;
            chapters.append(more["chapters"].as_array_mut().ok_or(INVALID)?);
            if chapters.len()>1600{return Err(LIMIT.into());}
        }
    }
    let mut rows=vec![];
    for c in chapters{
        if denied(&c,"locked") || denied(&c,"isPremium") || c.get("hasAccess").is_some_and(|v|v.as_bool()!=Some(true)){continue;}
        if SLUG=="nexcomic" && c["seriesSlug"]!=name{continue;}
        if !c["accessRoles"].is_null() && !array(&c["accessRoles"])?.iter().any(|r|r=="reader"){continue;}
        let number=scalar(&c["number"]).or_else(||scalar(&c["chapterNumber"])).unwrap_or_default();
        let title=scalar(&c["title"]).filter(|s|!s.trim().is_empty()).unwrap_or_else(||format!("Chapter {number}"));
        let title=if SLUG=="teamshadowi" && title!=format!("Chapter {number}"){
            format!("Chapter {number}: {title}")
        }else{title};
        let target=|url:String|format!("{url}?work={PREFIX}/{name}");
        if SLUG=="baetoon"{
            let mut groups=std::collections::BTreeSet::new();
            for v in array(&c["sources"])?{
                if unavailable(v){continue;}
                let group=required(&v["sourceName"])?;
                if !groups.insert(group){continue;}
                let mut row=chapter(target(format!("{BASE}/chapter-detail/{}",id(&v["id"])?)),title.clone())?;
                row.number=number.parse().ok();
                row.scanlator=Some(group.into());
                row.date_upload=upload(v);
                rows.push(row);
            }
            continue;
        }
        let url=match SLUG{
            "asuratoons"=>format!("{BASE}/chapter/{}",id(&c["slug"])?),
            "nexcomic"=>{
                let cid=required(&c["id"])?;
                let suffix=cid.split_once(':').map_or(cid,|(_,s)|s);
                format!("{key}/chapter/{}",segment(suffix)?)
            }
            "teamshadowi"=>format!("{BASE}/read/{name}/{}",segment(&number)?),
            "revivalscans"=>format!("{BASE}/read/{name}/{}",id(&c["id"])?),
            "desirescans"|"iromanga"=>format!("{key}/chapter/{}",segment(&number)?),
            _=>return Err(UNSUPPORTED.into())
        };
        let mut row=chapter(target(url),title)?;
        if SLUG=="nexcomic"{
            row.reader=Some(IndexedReader{id:segment(&number)?.to_owned(),pages:numbered_pages});
        }
        row.number=number.parse().ok();
        row.date_upload=upload(&c);
        rows.push(row);
    }
    if matches!(SLUG,"nexcomic"|"revivalscans"){
        rows.sort_by(|a,b|a.number.unwrap_or_default().total_cmp(&b.number.unwrap_or_default()));
    }else if matches!(SLUG,"asuratoons"|"baetoon"){rows.reverse();}
    Ok(rows)
}

pub fn pages(key:&str)->Reply<Vec<String>>{
    let (url,work)=key.split_once("?work=").ok_or(DENIED)?;
    let name=work.rsplit('/').next().ok_or(DENIED)?;
    let mut data=match SLUG{
        "iromanga"=>json(&format!("{BASE}/api/{}",path(url)?))?,
        "asuratoons"|"baetoon"|"teamshadowi"=>return upload_images(url,name),
        "desirescans"|"nexcomic"=>return numbered_pages(key,""),
        "revivalscans"=>next_data(url,&["/pages"])?,
        _=>return Err(UNSUPPORTED.into())
    };
    let pages=data["pages"].as_array_mut().ok_or(INVALID)?;
    pages.iter().map(|p|{
        let href=match SLUG{
            "revivalscans"=>&p["url"],
            "iromanga"=>&p["src"],
            _=>p
        };
        absolute(url,required(href)?)
    }).collect()
}
