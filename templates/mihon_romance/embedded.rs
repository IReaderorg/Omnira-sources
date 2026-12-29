//! Read inline public React server data without running page scripts.
//! Only already materialized JSON values are supported, never component or server calls.
use super::*;

pub(super) fn load(url: &str) -> ResultOf<Option<Value>> {
    let Some(path) = url.strip_prefix(SITE) else { return Ok(None); };
    let data = match MODULE {
        "aniverse" if path.starts_with("/manga/") => payload(&page(url)?,&["/manga/slug","/chapters"])?,
        "aniverse" if path.starts_with("/read/") => {
            let data=payload(&page(url)?,&["/pages","/locked"])?;
            if data["locked"]!=false { return Err(DENIED.into()); }
            data
        }
        "astralmanga" if path.starts_with("/manga/") => {
            let doc=page(url)?;
            if path.contains("/chapter/") { payload(&doc,&["/0/link","/0/orderId"])? }
            else { payload(&doc,&["/urlId","/title","/chapters"])? }
        }
        "poseidonscans" if path.starts_with("/serie/") => {
            if path.contains("/chapter/") {
                let data=payload(&page(url)?,&["/currentChapter","/initialData/images"])?;
                if !readable(&data["currentChapter"]) { return Err(DENIED.into()); }
                data
            } else { payload(&page(url)?,&["/slug","/title","/chapters","/categories"])? }
        }
        "rimuscans" if path.starts_with("/manga/") || path.starts_with("/read/") => {
            let doc=page(url)?;
            let mut series=serde_json::json!({});
            if path.starts_with("/manga/") {
                for node in doc.select("script[type='application/ld+json']")? {
                    let Ok(data)=serde_json::from_str::<Value>(&node.text()) else { continue; };
                    if data["name"].is_string() && data["image"].is_string() { series=data; break; }
                }
            }
            let list=payload(&doc,&["/0/number","/0/type"])?;
            if path.starts_with("/read/") {
                let chapter=path.rsplit('/').next().ok_or(BAD)?.parse::<f64>().map_err(|_|BAD)?;
                array(&list)?.iter().find(|row| readable(row) && row["number"].as_f64()==Some(chapter)).ok_or(DENIED)?.clone()
            } else {
                series["chapters"]=list;
                series
            }
        }
        "dropescan" if path.starts_with("/obras/") => payload(&page(url)?,&["/ObraId","/Chapters"])?,
        "leituramanga" if path.starts_with("/manga/") => {
            if path.contains("/chapter/") {
                let body = payload(&page(url)?,&["/chapter/images"])?;
                if !readable(&body["chapter"]) { return Err(DENIED.into()); }
                body
            } else {
                let body = payload(&page(url)?,&["/_id","/alternativeTitles"])?;
                if body["contentType"] == "novel" { return Err(DENIED.into()); }
                body
            }
        }
        "plumacomics" if path.starts_with("/title/") => {
            let doc = page(url)?;
            let mut data = payload(&doc,&["/chapters"])?;
            data["title"] = Value::String(need(&doc,"h1")?);
            data["cover"] = serde_json::json!(select(&doc,"img.object-cover@src")?);
            data["description"] = serde_json::json!(field(&doc,"div p.text-neutral-300.text-sm")?);
            data["genres"] = serde_json::json!(terms(&doc,"a[href*='?genre=']")?);
            data
        }
        "iimanga" if path.starts_with("/manga/") => payload(&page(url)?,&["/slug","/title","/chapters"])?,
        "colorcitoscan" if path.starts_with("/ver/") => {
            let data = payload(&page(url)?,&["/pages","/isLocked"])?;
            if data["isLocked"] != false { return Err(DENIED.into()); }
            serde_json::from_str(required(&data["pages"]["urlImg"])?).map_err(|_|BAD)?
        }
        "lycantoons" if path.starts_with("/series/") => {
            let segments: Vec<_> = path.trim_matches('/').split('/').collect();
            let doc = page(url)?;
            if segments.len() == 2 { payload(&doc,&["/slug","/title","/genre"])? }
            else { payload(&doc,&["/capitulos"])? }
        }
        "ortegascans" if path.starts_with("/serie/") => {
            if path.contains("/chapter/") { payload(&page(url)?,&["/images/0/index","/images/0/url"])? }
            else { payload(&page(url)?,&["/manga/chapters","/manga/title"])? }
        }
        "rocksmanga" if path.starts_with("/manga/") => {
            let doc = page(url)?;
            if path.contains("/chapter/") {
                let entry = payload(&doc,&["/chapter/pages","/manga"])?;
                if !readable(&entry["chapter"]) { return Err(DENIED.into()); }
                entry
            } else {
                let mut entry = payload(&doc,&["/readHref","/manga/title"])?;
                let mut series = payload(&doc,&["/mangaSlug","/chapters"])?;
                if series["mangaSlug"].as_str() != path.strip_prefix("/manga/") { return Err(BAD.into()); }
                let chapters = series["chapters"].as_array_mut().ok_or(BAD)?;
                chapters.sort_by_key(|v|std::cmp::Reverse(number(v,"id")));
                entry["chapters"] = series["chapters"].take();
                entry
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(data))
}

pub(super) fn rocks(url: &str) -> ResultOf<BookPage> {
    let doc = page(url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for item in doc.select(".catalog-grid-compact .unit, main .unit")? {
        let path = route(url,&need(&item,".info > a[href]@href")?)?;
        let Some(slug) = path.strip_prefix("manga/").and_then(|s| s.split('/').next()) else { continue; };
        if !seen.insert(slug.to_owned()) { continue; }
        let poster = select(&item,"img@src")?;
        books.push(book(clean(slug)?,&need(&item,".info > a[href]")?,poster.as_deref())?);
    }
    Ok(BookPage { books,has_next_page:doc.select_first("li.page-item > a.page-link[rel=next]")?.is_some() })
}
