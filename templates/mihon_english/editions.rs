// SPDX-License-Identifier: Apache-2.0
// Keiyoushi English readers with static HTML or JSON catalogs and literal flight reader data.
use super::*;
use serde_json::Value;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("values.rs");
include!("flight.rs");
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/controls.rs");

pub const RELATED:Option<Related>=if RECOMMENDATIONS{Some(related)}else{None};
pub fn direct()->Option<LinkHandler>{Some(details)}
pub fn filters()->Vec<FilterDef>{
    match SLUG{
        "lgbtoon"=>vec![choice("sort","Order",&["chapter_updated_at:desc","views_7d:desc","created_at:desc","views_total:desc","follows_total:desc"]),
            choice("demographics","Subgenre",&["All","boys-love","girls-love"]),choice("type","Type",&["All","manga","manhwa","manhua","other"])],
        "toonhub"=>vec![choice("genre","Genre",&["All","adventure","business","cheating","comedy","drama","exclusive","family","fantasy","harem","historical","mystery","psychological","romance","school-life","sci-fi","sport"])],
        "yaoihub"=>vec![choice("sort","Order",&["popular","updated"])],
        _=>vec![]
    }
}

fn list_route(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<String>{
    let latest=listing=="latest";
    let search=listing=="search";
    let term=encode(q);
    let route=match SLUG{
        "pornhwadbreader" if search=>format!("browse?q={term}&page={n}"),
        "pornhwadbreader" if latest=>format!("browse?page={n}"),
        "pornhwadbreader"=>format!("browse?sort=read&page={n}"),
        "yaoihub" if !term.is_empty()=>format!("search?q={term}&page={n}"),
        "yaoihub"=>{
            let sort=if latest || (search && field(f,"sort")=="updated"){"updated"}else{"popular"};
            format!("manga?sort={sort}&page={n}")
        }
        "lgbtoon"=>{
            let order=match (listing,field(f,"sort")){("popular",_)=>"views_7d:desc",("search",s) if !s.is_empty()=>s,_=>"chapter_updated_at:desc"};
            let mut route=format!("api/titles?sort={}&page={n}&limit=24",encode(order));
            if !term.is_empty(){route.push_str(&format!("&keyword={term}"));}
            for key in ["demographics","type"]{
                let value=field(f,key);
                if !matches!(value,""|"All"){route.push_str(&format!("&{key}={}",encode(value)));}
            }
            route
        }
        "toonhub" if latest=>"new/".into(),
        "toonhub" if search=>match field(f,"genre"){""|"All"=>"comics/".into(),s=>format!("genres/{}/",segment(s)?)},
        "toonhub"=>"popular/".into(),
        "readcomicsonlinelol" if latest=>format!("api/comics/browse?tab=latest&offset={}&limit=20",(n-1)*20),
        "readcomicsonlinelol"=>"comics".into(),
        "eightmusesxxx"=>{
            let page=if n==1{String::new()}else{format!("page/{n}")};
            if term.is_empty(){format!("comics/{page}").trim_end_matches('/').into()}else{format!("{page}?s={term}")}
        }
        _=>return Err(UNSUPPORTED.into())
    };
    Ok(format!("{BASE}/{route}"))
}

fn cards(doc:&Node)->Reply<Vec<BookItem>>{
    let (selector,heading)=if SLUG=="yaoihub"{("a[href^='/read/']:has(h3)","h3")}else{("article.cover-card:has(h3.cover-title a)","h3.cover-title a")};
    let mut books=vec![];
    for card in doc.select(selector)?{
        let label=first(&card,heading)?;
        let a=if SLUG=="yaoihub"{&card}else{&label};
        let key=link(BASE,&a.attr("href").ok_or(INVALID)?)?;
        books.push(BookItem{key,title:label.text(),author:None,cover_url:cover(BASE,card.select_first("img")?.and_then(|i|i.attr("src")))});
    }
    Ok(books)
}

fn picture(v:&Value)->Option<String>{
    let from=|k:&str|v[k].as_array().into_iter().flatten();
    let image=match SLUG{
        "eightmusesxxx"=>from("pages").find(|i|i["label"]=="cover").and_then(|i|scalar(&i["image_url"])),
        "toonhub"=>from("images").find(|i|i["kind"]=="thumbnail" && i["size"]=="original").and_then(|i|scalar(&i["url"])),
        _=>["image","poster","cover"].iter().find_map(|&k|scalar(&v[k]))
    };
    cover(BASE,image)
}

fn card(v:&Value)->Reply<BookItem>{
    let key=if SLUG=="lgbtoon"{link(BASE,required(&v["href"])?)?}
        else{format!("{BASE}/{}/{}{}",PREFIX,id(&v["slug"])?,if SLUG=="toonhub"{"/"}else{""})};
    let title=required(&v[if SLUG=="eightmusesxxx"{"name"}else{"title"}])?.into();
    Ok(BookItem{key,title,cover_url:picture(v),author:None})
}

pub fn browse(listing:&str,q:&str,n:u32,f:&[FilterValue])->Reply<BookPage>{
    let url=list_route(listing,q,n,f)?;
    if matches!(SLUG,"yaoihub"|"pornhwadbreader"){
        let doc=document(&url)?;
        let more=if SLUG=="yaoihub"{
            doc.select("a[href*='page=']")?.iter().any(|a|a.attr("href").is_some_and(|s|s.split(['?','&']).any(|v|v==format!("page={}",n+1))))
        }else{doc.select("nav.pagination a.pagination-step")?.iter().any(|a|a.text().contains("Next"))};
        return Ok(BookPage{books:cards(&doc)?,has_next_page:more});
    }
    let raw=get(&url)?;
    let (list,more)=match SLUG{
        "toonhub"=>(flight(&raw,&["/data","/totalPages"])?["data"].take(),false),
        "eightmusesxxx"=>(flight(&raw,&["/items"])?["items"].take(),
            Node::parse(&raw)?.select_first("nav.pagination a.pagination-direction[aria-disabled=false]:last-child")?.is_some()),
        "readcomicsonlinelol" if listing=="latest"=>{
            let mut v:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
            (v["comics"].take(),v["hasMore"].as_bool().ok_or(INVALID)?)
        }
        "readcomicsonlinelol"=>(flight(&raw,&["/comics"])?["comics"].take(),false),
        "lgbtoon"=>{
            let mut v:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
            (v["data"]["items"].take(),v["data"]["totalPages"].as_u64().ok_or(INVALID)?>u64::from(n))
        }
        _=>return Err(UNSUPPORTED.into())
    };
    let mut books=vec![];
    let query=q.to_lowercase();
    for v in array(&list)?{
        let item=card(v)?;
        if matches!(SLUG,"toonhub"|"readcomicsonlinelol") && !item.title.to_lowercase().contains(&query){continue;}
        books.push(item);
    }
    Ok(BookPage{books,has_next_page:more})
}

fn related(key:&str)->Reply<Vec<BookItem>>{
    if SLUG=="pornhwadbreader"{
        let section=document(key)?.select_first("section[aria-labelledby=similar-heading]")?;
        return section.as_ref().map(cards).transpose().map(Option::unwrap_or_default);
    }
    let v=next_data(&format!("{key}?_rsc"),&["/comic"])?;
    v["recommendations"].as_array().into_iter().flatten().map(card).collect()
}

fn series(key:&str)->Reply<Value>{
    let path=path(key)?.trim_end_matches('/');
    let (prefix,tail)=path.split_once('/').ok_or(DENIED)?;
    if prefix!=PREFIX{return Err(DENIED.into());}
    segment(tail)?;
    match SLUG{
        "lgbtoon"=>next_data(key,&["/chapters","/url","/title"]),
        "eightmusesxxx"=>Ok(next_data(&format!("{key}?_rsc"),&["/comic/name"])?["comic"].take()),
        "toonhub"=>next_data(key,&["/episodes","/slug"]),
        "readcomicsonlinelol"|"yaoihub"=>{
            for script in document(key)?.select("script[type='application/ld+json']")?{
                let html=script.outer_html();
                if let Some((_,body))=html.split_once('>') && let Some(content)=body.strip_suffix("</script>")
                    && let Ok(v)=serde_json::from_str::<Value>(content) && v["name"].is_string(){return Ok(v);}
            }
            Err(INVALID.into())
        }
        _=>Err(UNSUPPORTED.into())
    }
}

fn labels(v:&Value)->Vec<String>{
    v.as_array().into_iter().flatten().filter_map(|s|scalar(s).or_else(||scalar(&s["name"])).or_else(||scalar(&s["title"]))).collect()
}

pub fn details(key:&str)->Reply<BookDetails>{
    if SLUG=="pornhwadbreader"{
        let main=first(&document(key)?,"section.series-main")?;
        return Ok(BookDetails{key:key.into(),title:first(&main,"h1#series-title")?.text(),
            cover_url:cover(key,main.select_first(".series-cover img")?.and_then(|v|v.attr("src"))),
            author:main.select_first("p.credits > span a")?.map(|v|v.text()),
            genres:main.select("ul[aria-label=Genres] a")?.iter().map(Node::text).collect(),
            description:main.select_first(".synopsis > p")?.map(|v|v.text()),status:None});
    }
    let v=series(key)?;
    let author=[labels(&v["authors"]),labels(&v["author"])].concat().join(", ");
    let genres=["genre","genres","categories","tags"].iter().flat_map(|&k|labels(&v[k])).collect();
    Ok(BookDetails{key:key.into(),title:scalar(&v["title"]).or_else(||scalar(&v["name"])).ok_or(INVALID)?,
        author:scalar(&v["author"]["name"]).or_else(||(!author.is_empty()).then_some(author)),
        cover_url:picture(&v),genres,status:scalar(&v["status"]),
        description:scalar(&v["description"]).or_else(||v["synopsisHtml"].as_str().and_then(|s|Node::parse(s).ok()).map(|v|v.text()))})
}

fn editions(key:&str)->Reply<Vec<ChapterRow>>{
    let doc=document(key)?;
    let mut starts=vec![key.to_owned()];
    for link_node in doc.select(".edition-switch a:not([aria-current])")?{
        starts.push(link(key,&link_node.attr("href").ok_or(INVALID)?)?);
    }
    let mut entries=vec![];
    let mut seen=std::collections::BTreeSet::new();
    let mut initial=Some(doc);
    for mut url in starts{
        let mut position=f32::MAX;
        loop{
            if !seen.insert(url.clone()){break;}
            if seen.len()>10{return Err(LIMIT.into());}
            let page=if let Some(page)=initial.take(){page}else{document(&url)?};
            for row in page.select("ol.chapter-list > li:has(a[data-edition])")?{
                let a=first(&row,"a[data-edition]")?;
                let mut c=chapter(link(&url,&a.attr("href").ok_or(INVALID)?)?,first(&a,".chapter-title")?.text())?;
                c.scanlator=a.attr("data-edition");
                c.number=row.attr("data-number").and_then(|s|s.parse().ok());
                c.date_upload=a.select_first("time")?.and_then(|t|t.attr("datetime")).and_then(|s|utilities::date(&s).ok());
                if let Some(n)=c.number.filter(|n|n.is_finite()&&*n>=0.){position=n;}
                entries.push((position,c));
            }
            let Some(next)=page.select(".chapter-results nav.pagination a.pagination-step")?.into_iter().find(|a|a.text().contains("Next")) else{break};
            url=link(&url,&next.attr("href").ok_or(INVALID)?)?;
        }
    }
    entries.sort_by(|a,b|b.0.total_cmp(&a.0));
    Ok(entries.into_iter().rev().map(|(_,row)|row).collect())
}

pub fn chapters(key:&str)->Reply<Vec<ChapterRow>>{
    if SLUG=="pornhwadbreader"{return editions(key);}
    let data=match SLUG{
        "readcomicsonlinelol"=>next_data(key,&["/issues"])?,
        "yaoihub"=>next_data(key,&["/chapters","/mangaSlug"])?,
        _=>series(key)?
    };
    let list=match SLUG{"readcomicsonlinelol"=>"issues","toonhub"=>"episodes",_=>"chapters"};
    let mut rows=vec![];
    let base=key.trim_end_matches('/');
    for c in array(&data[list])?{
        if SLUG=="toonhub" && (c["accessType"]!="free" || c.get("comingSoon").is_some_and(|v|v.as_bool()!=Some(false))){continue;}
        let route=match SLUG{
            "lgbtoon"=>format!("{base}/chapter/{}",id(&c["id"])?),
            "toonhub"=>format!("{base}/{}/?work={}",id(&c["slug"])?,path(key)?),
            _=>format!("{base}/{}",id(&c["slug"])?)
        };
        let number=scalar(&c["number"]).or_else(||scalar(&c["episodeNumber"]));
        let mut title=scalar(&c["title"]).or_else(||scalar(&c["name"])).unwrap_or_default();
        if let Some(s)=c["episodeName"].as_str().filter(|s|!s.is_empty()){title.push_str(&format!(": {s}"));}
        if let Some(n)=&number && SLUG!="toonhub"{
            title=if title.is_empty(){format!("Chapter {n}")}else{format!("Chapter {n} - {title}")};
        }
        let mut row=chapter(route,title)?;
        row.number=number.and_then(|s|s.parse().ok());
        row.scanlator=scalar(&c["source"]);
        row.date_upload=["publishedAt","scheduledPublishAt","createdAt","releaseDate"].iter()
            .find_map(|&k|c[k].as_str().and_then(|s|utilities::date(s).ok()));
        rows.push(row);
    }
    if matches!(SLUG,"readcomicsonlinelol"|"lgbtoon"){rows.reverse();}
    Ok(rows)
}

pub fn pages(key:&str)->Reply<Vec<String>>{
    let url=if SLUG=="toonhub"{key.split_once("?work=").ok_or(DENIED)?.0}else{key};
    let mut payload=match SLUG{
        "toonhub"=>next_data(url,&["/panels"])?["panels"].take(),
        "lgbtoon"=>next_data(url,&["/initialPages"])?["initialPages"].take(),
        "pornhwadbreader"=>next_data(url,&["/edition","/pages"])?["pages"].take(),
        "eightmusesxxx"=>next_data(&format!("{url}?_rsc"),&["/comic/pages"])?["comic"]["pages"].take(),
        "yaoihub"=>next_data(url,&["/images"])?["images"].take(),
        "readcomicsonlinelol"=>next_data(url,&["/pages"])?["pages"].take(),
        _=>return Err(UNSUPPORTED.into())
    };
    let list=payload.as_array_mut().ok_or(INVALID)?;
    if matches!(SLUG,"toonhub"|"pornhwadbreader"){
        let order=if SLUG=="toonhub"{"index"}else{"ordinal"};
        if list.iter().any(|p|p[order].as_u64().is_none()){return Err(INVALID.into());}
        list.sort_by_key(|p|p[order].as_u64());
    }
    let mut images=vec![];
    for item in list{
        if SLUG=="eightmusesxxx" && item["label"]!="page"{continue;}
        let value=match SLUG{"eightmusesxxx"=>&item["image_url"],"lgbtoon"=>&*item,_=>&item["url"]};
        images.push(absolute(url,required(value)?)?);
    }
    Ok(images)
}
