//! Apache-2.0. Keiyoushi src/es/leermangaesp and src/es/lectorjpg, 79b9d048914d.
//! JSON title lists with document-based chapter navigation.
use super::*;

pub(super) fn catalog(mode:&str,q:&str,n:u32,f:&[FilterValue])->ResultOf<BookPage> {
    let jpg=MODULE=="lectorjpg";
    let popular=mode=="popular";
    let mut url=format!("{}{}",if jpg { crate::ORIGINS[1] } else { SITE },
        params(CONFIG.routes[if popular {0} else if mode=="latest" {1} else {2}],n,q));
    if mode=="search" {
        if !q.is_empty() { parameter(&mut url,if jpg {"name"} else {"query"},q); }
        form(&mut url,f)?;
    }
    if n>1 && (popular || !jpg && mode=="latest") { return Err("source.removed".into()); }
    let [selector,slug,name,poster]=CONFIG.cards;
    let mut data=if jpg {
        if n>12 { return Err(LIMIT.into()); }
        let mut current=url.clone();
        for _ in 1..n {
            let response=xhr_json(&current)?;
            let cursor=required(&response["next_cursor"])?;
            current=url.clone();
            parameter(&mut current,"cursor",cursor);
        }
        xhr_json(&current)?
    } else if popular {
        serde_json::from_str(&need(&page(&url)?,selector)?).map_err(|_|BAD)?
    } else { xhr_json(&url)? };
    let has_next_page=if jpg {
        !popular && n<12 && string(&data["next_cursor"]).is_some()
    } else { data["total_pages"].as_u64().is_some_and(|v| v>u64::from(n)) };
    if jpg { data=data.pointer_mut(selector).ok_or(BAD)?.take(); }
    else if mode=="search" { data=data["resultados"].take(); }
    let mut books=vec![];
    let mut seen=BTreeSet::new();
    for item in array(&data)? {
        let key=clean(required(&item[slug])?)?;
        if !seen.insert(key) { continue; }
        let path=format!("{}{key}{}",CONFIG.prefix,if jpg { "" } else { "/" });
        let art=string(&item[poster]).map(|v|if jpg { v } else {
            format!("{}/file/leermangaesp/{}",crate::ORIGINS[1],v.trim_start_matches('/'))
        });
        books.push(book(&path,required(&item[name])?,art.as_deref())?);
    }
    Ok(BookPage {books,has_next_page})
}

pub(super) fn jpg(doc:&Node)->ResultOf<Images> {
    for script in doc.select(CONFIG.images[0])? {
        let text=script.text();
        if !text.contains("svelteKit") { continue; }
        let Some((_,json))=text.split_once(CONFIG.images[1]) else { continue; };
        let rows=serde_json::Deserializer::from_str(json).into_iter::<Vec<String>>().next()
            .ok_or(BAD)?.map_err(|_|BAD)?;
        return direct(rows.into_iter().map(|v|image(SITE,&v)).collect::<ResultOf<Vec<_>>>()?);
    }
    Err(BAD.into())
}

pub(super) fn extras(doc:Node,url:&str,n:u32)->ResultOf<(Node,bool)> {
    match MODULE {
        "mangakawaii"=>{
            let base=match select(&doc,"[data-url*=chapitres]@data-url")? {
                Some(raw)=>at(url,&raw)?,
                None=>format!("{}/chapitres",url.trim_end_matches('/')),
            };
            if !base.starts_with(&format!("{SITE}/")) {return Err(DENIED.into());}
            let chunk=|number:u32| {
                let mut address=base.clone();
                parameter(&mut address,"page",&number.to_string());
                page(&address)
            };
            let current=if n==1 && doc.select_first("div.ch-row")?.is_some() {doc} else {chunk(n)?};
            let more=chunk(n+1)?.select_first("div.ch-row")?.is_some();
            Ok((current,more))
        }
        "submanhwa"=>{
            let work=need(&doc,"#item-rating@data-item")?;
            let data=xhr_json(&format!("{SITE}/lista-capitulos/serie/{}?orden=desc&offset={}&limit=50",
                decimal(&work)?,(n-1).saturating_mul(50)))?;
            Ok((public(Node::parse(required(&data["html"])?)?)?,data["mas"]==true))
        }
        "animebbg"=>{
            let current=if n==1 {doc} else {page(&format!("{}/capitulos?page={n}",url.trim_end_matches('/')))?};
            let more=current.select_first("a.pageNav-jump--next")?.is_some();
            Ok((current,more))
        }
        "plottwistnofansub"=>{
            let work=select(&doc,"#mn-detail-load-more@data-manga")?;
            if n==1 { return Ok((doc,work.is_some())); }
            let id=decimal(work.as_deref().ok_or(BAD)?)?;
            let data=form_query(&format!("{SITE}/wp-admin/admin-ajax.php"),
                &format!("action=plot_load_chapters&manga_id={id}&page={}",n-1))?;
            if data["success"]!=true { return Err(DENIED.into()); }
            let body=&data["data"];
            Ok((public(Node::parse(required(&body["html"])?)?)?,body["has_more"]==true))
        }
        "leermangaesp"=>{
            if n>12 { return Err(LIMIT.into()); }
            let mut current=doc;
            let mut link=url.to_string();
            for _ in 1..n {
                let next=at(&link,&need(&current,"#more-link@href")?)?;
                if next==link || !next.starts_with(&format!("{SITE}/")) { return Err(DENIED.into()); }
                current=page(&next)?;
                link=next;
            }
            let more=n<12 && current.select_first("#more-link")?.is_some();
            Ok((current,more))
        }
        _=>Ok((doc,false)),
    }
}
