// SPDX-License-Identifier: Apache-2.0
// Series and reader links from the corresponding src/en Kotlin handlers.
// Only rebuild paths where upstream uses pathSegments or encodedPath.

fn directory_href(base:&str,value:&str)->Reply<String>{
    let raw=value.trim();
    if raw.is_empty() || raw.starts_with('#'){return Err(INVALID.into());}
    let before_fragment=raw.split('#').next().ok_or(INVALID)?;
    let href=if matches!(SLUG,"manhwalike"|"mangahere"|"mangacherri"|"mangastash"|"kaliscansorg"|"keroscans"){
        before_fragment.split('?').next().ok_or(INVALID)?
    }else{before_fragment};
    if href.is_empty(){return Err(INVALID.into());}
    if SLUG=="mangademon"{
        if href.to_ascii_lowercase().contains("%3f"){return Err(INVALID.into());}
        return link(base,&href.replace(' ',"%20"));
    }
    link(base,href)
}

fn open_series(key:&str)->Reply<BookDetails>{
    let raw=path(key)?.trim_end_matches('/');
    let parts:Vec<_>=raw.split('/').collect();
    let one=|s:&str|->Reply<String>{
        if s.is_empty() || s.len()>180 || s.contains(['/', '\\','?','#',':']) ||
            s.to_ascii_lowercase().contains("%2f"){return Err(DENIED.into());}
        Ok(s.to_owned())
    };
    let resolved=match (SLUG,parts.as_slice()){
        ("mangacherri",["read",number,..])=>{
            let id=number.parse::<u64>().map_err(|_|DENIED)?;
            let doc=document(&format!("{BASE}/read/{id}"))?;
            let slug=text(&doc,"[data-cherri-reader]@data-manga-slug")?.ok_or(INVALID)?;
            format!("{BASE}/title/{}",one(&slug)?)
        }
        ("mangacherri",["title",slug,..])=>format!("{BASE}/title/{}",one(slug)?),
        ("mangastash",[slug])=>format!("{BASE}/{}/",one(slug)?),
        ("mangastash",[slug,chapter]) if chapter.starts_with("chapter-")=>format!("{BASE}/{}/",one(slug)?),
        ("zipcomic",[_])=>{
            let page=document(key)?;
            if node(&page,"#images")?.is_some(){
                let parent=href(&page,"ol.breadcrumb li:nth-last-child(2) a",key)?;
                path(&parent)?;
                parent
            }else{
                return details_from(key,page);
            }
        }
        ("keroscans",["series","comic",slug])=>format!("{BASE}/series/comic/{}",one(slug)?),
        ("weebcentral",["series",id,slug,..])=>format!("{BASE}/series/{}/{}",one(id)?,one(slug)?),
        ("manhwalike",["manhwa",slug,..])=>format!("{BASE}/manhwa/{}",one(slug)?),
        ("kaliscansorg",["series",slug,..])=>format!("{BASE}/series/{}",one(slug)?),
        ("manhwa210",["manga",slug,..])=>format!("{BASE}/manga/{}",one(slug)?),
        ("manhwax",["webtoon",slug,..])=>format!("{BASE}/webtoon/{}",one(slug)?),
        ("mangahere",["manga",slug,..])=>format!("{BASE}/manga/{}/",one(slug)?),
        ("mangacherri"|"mangastash"|"zipcomic"|"keroscans"|"weebcentral"|"manhwalike"|
            "kaliscansorg"|"manhwa210"|"manhwax"|"mangahere",_)=>return Err(DENIED.into()),
        _=>return details(key)
    };
    path(&resolved)?;
    details(&resolved)
}
