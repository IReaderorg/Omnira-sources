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
            books.push(BookItem{key:format!("{BASE}/read/{slug}/"),title:row["t"].as_str().ok_or(INVALID)?.into(),author:None,cover_url:None});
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
