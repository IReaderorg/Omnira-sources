// SPDX-License-Identifier: Apache-2.0
// Public JSON fragments and forms used by the standalone HTML readers.
use serde_json::Value;

fn submit(url:&str,body:String,mime:&str)->Reply<String>{
    let mut req=HostHttpRequest::post(local(url)?,body);
    req.headers.insert("Content-Type".into(),mime.into());
    if SLUG=="manhuaplustop"{
        req.headers.insert("X-Requested-With".into(),"XMLHttpRequest".into());
        req.headers.insert("Accept".into(),"application/json, text/javascript, */*".into());
    }
    response(http::request(&req)?)
}

fn catalog_json(url:&str,n:u32,index:usize,q:&str)->Reply<BookPage>{
    let raw=if SLUG=="mangayi"{
        let params=if index==0{serde_json::json!({"p":n,"t":1})}else{serde_json::json!({"p":n,"s":q})};
        submit(url,params.to_string(),"application/json")?
    }else{get(url)?};
    let data:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
    let mut books=vec![];
    let mut has_next_page=false;
    if SLUG=="heytoon"{
        for comic in data.as_array().ok_or(INVALID)?{
            let key=link(BASE,comic["linkComic"].as_str().ok_or(INVALID)?)?;
            let key=key.split('?').next().ok_or(INVALID)?.to_owned();
            books.push(BookItem{key,title:comic["title"].as_str().ok_or(INVALID)?.into(),author:None,
                cover_url:cover(BASE,comic["raw_thumb"].as_str().map(str::to_owned))});
        }
    }else{
        let rows=data["results"].as_array().ok_or(INVALID)?;
        for row in rows{
            let slug=row["i"].as_str().ok_or(INVALID)?;
            if slug.contains(['/','?','#']){return Err(INVALID.into());}
            let image=format!("https://scp.keterfoundation.com/cover/{slug}.jpg");
            books.push(BookItem{key:format!("{BASE}/read/{slug}/"),title:row["t"].as_str().ok_or(INVALID)?.into(),author:None,
                cover_url:(origin(&image)?=="https://scp.keterfoundation.com").then_some(image)});
        }
        has_next_page=!rows.is_empty() && u64::from(n)*(rows.len() as u64)<data["total"].as_u64().ok_or(INVALID)?;
    }
    Ok(BookPage{books,has_next_page})
}

fn bato_index(key:&str)->Reply<Vec<ChapterRow>>{
    let slug=path(key)?.trim_end_matches('/').rsplit('/').next().ok_or(INVALID)?;
    let mut req=HostHttpRequest::get(format!("{BASE}/get-chapter-list?slug={}",encode(slug)));
    req.headers.insert("X-Requested-With".into(),"XMLHttpRequest".into());
    let data:Value=serde_json::from_str(&response(http::request(&req)?)?).map_err(|_|INVALID)?;
    let mut rows=vec![];
    for c in data["data"].as_array().ok_or(INVALID)?.iter().rev(){
        let tail=c["chapter_slug"].as_str().ok_or(INVALID)?;
        if tail.contains(['/','?','#']){return Err(INVALID.into());}
        let mut row=chapter(format!("{BASE}/read/{slug}/{tail}"),c["chapter_name"].as_str().ok_or(INVALID)?.into())?;
        row.date_upload=c["updated_at"].as_str().and_then(|s|utilities::date(s).ok());
        rows.push(row);
    }
    Ok(rows)
}

fn image_list(key:&str)->Reply<Node>{
    for script in document(key)?.select("script")?{
        let raw=script.outer_html();
        let Some((_,tail))=raw.split_once("const CHAPTER_ID") else{continue};
        let s=tail.trim_start().strip_prefix('=').ok_or(INVALID)?.trim_start();
        let id=s.split(|c:char|!c.is_ascii_digit()).next().filter(|s|!s.is_empty()&&s.len()<=20).ok_or(INVALID)?;
        let raw=submit(&format!("{BASE}/ajax/image/list/chap/{id}"),String::new(),"application/x-www-form-urlencoded")?;
        let result:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
        return Node::parse(result["html"].as_str().ok_or(INVALID)?);
    }
    Err(INVALID.into())
}

fn gallery_item(node:&Node,key:&str)->Reply<String>{
    let raw=text(node,"a[href]@href")?.ok_or(INVALID)?;
    link(key,raw.split(['?','#']).next().ok_or(INVALID)?)
}

fn gallery_index(key:&str)->Reply<Vec<ChapterRow>>{
    let doc=document(key)?;
    let id=path(key)?.trim_end_matches('/').rsplit('/').next().ok_or(INVALID)?;
    let prefix=format!("{BASE}/e/{id}/c");
    let mut rows=vec![];
    let mut seen=std::collections::BTreeSet::new();
    for node in doc.select(".thumbs .wrap_item:has(a[href])")?{
        let url=gallery_item(&node,key)?;
        let Some(n)=url.strip_prefix(&prefix).and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()) else{continue};
        if !seen.insert(url.clone()){continue;}
        let mut row=chapter(url,format!("Chapter {n}"))?;
        row.number=Some(n);
        rows.push(row);
    }
    rows.sort_by(|a,b|a.number.unwrap_or_default().total_cmp(&b.number.unwrap_or_default()));
    Ok(rows)
}

fn gallery_images(key:&str)->Reply<Vec<String>>{
    let (gallery,_)=key.rsplit_once("/c").ok_or(DENIED)?;
    let mut images=vec![];
    for node in document(gallery)?.select(".thumbs .wrap_item:has(a[href])")?{
        if gallery_item(&node,gallery)?==key{
            let img=first(&node,"img")?;
            images.push(absolute(gallery,&attr(&img,ATTRIBUTES).ok_or(INVALID)?)?);
        }
    }
    Ok(images)
}

fn kura_catalog(url:&str,n:u32)->Reply<BookPage>{
    let mut req=HostHttpRequest::get(local(url)?);
    req.headers.insert("X-Requested-With".into(),"XMLHttpRequest".into());
    let data:Value=serde_json::from_str(&response(http::request(&req)?)?).map_err(|_|INVALID)?;
    let mut books=vec![];
    for item in data["data"].as_array().ok_or(INVALID)?{
        let key=link(BASE,item["normalized_title"].as_str().ok_or(INVALID)?)?;
        let image=item["thumb"].as_str().or(item["cover_image_url"].as_str());
        books.push(BookItem{key,title:item["title"].as_str().ok_or(INVALID)?.into(),author:None,cover_url:cover(BASE,image.map(str::to_owned))});
    }
    let total=data["total"].as_u64().unwrap_or(0);
    let more=books.len()==18 && (total==0 || 18*u64::from(n)<total);
    Ok(BookPage{books,has_next_page:more})
}

fn mobile_reader(key:&str)->Reply<Vec<String>>{
    let mobile=*ORIGINS.get(1).ok_or(DENIED)?;
    let tail=path(key)?.strip_prefix("manga/").ok_or(DENIED)?;
    let mut url=format!("{mobile}/roll_manga/{tail}");
    if SLUG=="mangahere"{
        url.truncate(url.rfind('/').ok_or(INVALID)?+1);
    }
    let res=http::get(&url)?;
    if !res.final_url.starts_with(&format!("{mobile}/roll_manga/")){return Err(DENIED.into());}
    let doc=Node::parse(&response_from(res,mobile)?)?;
    let mut pages=vec![];
    for img in doc.select(PICTURES)?{
        let value=absolute(&url,&attr(&img,ATTRIBUTES).ok_or(INVALID)?)?;
        if value.contains("images/war.jpg"){return Err(DENIED.into());}
        pages.push(value);
    }
    Ok(pages)
}

fn town_reader(key:&str)->Reply<Vec<String>>{
    let doc=document(key)?;
    let mut pages=vec![];
    for option in doc.select("select#top_chapter_list ~ div.page_select option")?{
        if option.text().to_lowercase().contains("featured"){continue;}
        if pages.len()>=12{return Err(LIMIT.into());}
        let url=link(key,&option.attr("value").ok_or(INVALID)?)?;
        let image=if url==key{first(&doc,PICTURES)?}else{first(&document(&url)?,PICTURES)?};
        pages.push(absolute(&url,&attr(&image,ATTRIBUTES).ok_or(INVALID)?)?);
    }
    if pages.is_empty(){
        for image in doc.select(PICTURES)?{pages.push(absolute(key,&attr(&image,ATTRIBUTES).ok_or(INVALID)?)?);}
    }
    Ok(pages)
}

fn public_cards(key:&str)->Reply<Vec<ChapterRow>>{
    let doc=document(key)?;
    let id=text(&doc,"#post_manga_id@value")?.ok_or(INVALID)?;
    let form=format!("action=baka_ajax&type=load_chapters_paginated&parent_id={}&per_page=10000&order=newest_first",encode(&id));
    let raw=submit(&format!("{BASE}/wp-admin/admin-ajax.php"),form,"application/x-www-form-urlencoded")?;
    let data:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
    let cards=Node::parse(data["data"]["html"].as_str().ok_or(INVALID)?)?;
    let mut rows=vec![];
    for c in cards.select(".comic-card")?.into_iter().rev(){
        if c.select_first(".fa-crown")?.is_some(){continue;}
        let Some(a)=c.select_first("a")? else{continue};
        rows.push(chapter(format!("{}?work={}",href(&a,".",key)?,path(key)?),a.attr("title").ok_or(INVALID)?)?);
    }
    Ok(rows)
}

fn volumes(key:&str)->Reply<Vec<ChapterRow>>{
    let doc=document(key)?;
    let posts=doc.select("#vols li[data-id]")?;
    if posts.len()>1000{return Err(LIMIT.into());}
    let ids=posts.iter().map(|p|p.attr("data-id").and_then(|s|s.parse::<u64>().ok()).ok_or(INVALID)).collect::<Result<Vec<_>,_>>()?;
    let mut dates=std::collections::BTreeMap::new();
    for chunk in ids.chunks(100){
        let list=chunk.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let url=format!("{BASE}/wp-json/wp/v2/chapter?include={}&per_page=100&_fields=id%2Cdate_gmt",encode(&list));
        let data:Value=serde_json::from_str(&get(&url)?).map_err(|_|INVALID)?;
        for v in data.as_array().ok_or(INVALID)?{
            if let (Some(id),Some(date))=(v["id"].as_u64(),v["date_gmt"].as_str()){
                dates.insert(id,utilities::date(&format!("{date}Z")).ok());
            }
        }
    }
    let mut names=std::collections::BTreeMap::new();
    for section in doc.select(".volume")?{
        let Some(name)=text(&section,".vol-head .name")? else{continue};
        for p in section.select("li[data-id]")?{
            if let Some(id)=p.attr("data-id").and_then(|s|s.parse::<u64>().ok()){names.insert(id,name.clone());}
        }
    }
    let mut rows=vec![];
    for (post,id) in posts.iter().zip(ids){
        let mut title=text(post,".ttl")?.ok_or(INVALID)?;
        if let Some(name)=names.get(&id){title=format!("{name} - {title}");}
        let mut row=chapter(format!("{}/{id}",key.trim_end_matches('/')),title)?;
        row.date_upload=dates.get(&id).copied().flatten();
        row.number=post.attr("data-text").and_then(|s|s.split_whitespace().next_back()?.parse().ok());
        row.volume=names.get(&id).and_then(|s|s.split_whitespace().next_back()?.parse().ok());
        rows.push(row);
    }
    rows.sort_by(|a,b|a.number.unwrap_or_default().total_cmp(&b.number.unwrap_or_default()));
    Ok(rows)
}
