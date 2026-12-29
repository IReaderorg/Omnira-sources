// SPDX-License-Identifier: Apache-2.0
// Use only the page arrays advertised by the corresponding chapter.
include!("flight.rs");

fn embedded_pages(key:&str)->Reply<Vec<String>>{
    if SLUG=="manhwax"{
        let mut segments=path(key)?.trim_end_matches('/').split('/');
        let (_,Some(series),Some(number),None)=(segments.next(),segments.next(),segments.next(),segments.next()) else{return Err(INVALID.into())};
        let raw=get(&format!("{BASE}/api/chapter/{series}/{number}"))?;
        let data:Value=serde_json::from_str(&raw).map_err(|_|INVALID)?;
        return data["images"].as_array().ok_or(INVALID)?.iter().map(|img|{
            let url=img.as_str().ok_or(INVALID)?;
            origin(url)?;
            Ok(format!("{BASE}/api/img?url={}",encode(url)))
        }).collect();
    }
    if SLUG=="yiffcomics"{
        let reader=next_data(key,&["/prefix","/pages"])?;
        let prefix=reader["prefix"].as_str().ok_or(INVALID)?;
        return reader["pages"].as_array().ok_or(INVALID)?.iter().map(|p|{
            absolute(key,&format!("{prefix}{}",p["m"].as_str().ok_or(INVALID)?))
        }).collect();
    }
    let doc=series(key)?;
    let selector=if SLUG=="hentaihere"{"script[data-reader-data]"}else{"script"};
    for script in doc.select(selector)?{
        let raw=script.outer_html();
        let body=raw.split_once('>').and_then(|(_,v)|v.strip_suffix("</script>")).ok_or(INVALID)?;
        if SLUG=="myadultcomics"{
            if !body.contains("let template"){continue;}
            let mut urls=vec![];
            for part in body.split("src=").skip(1){
                let Some(quote @ ('\''|'"'))=part.chars().next() else{continue};
                if let Some((path,_))=part[1..].split_once(quote) && path.starts_with("books/"){
                    urls.push(link(BASE,&format!("/{path}"))?);
                }
            }
            return Ok(urls);
        }
        let (field,data)=if SLUG=="mymangalist"{
            let Some((_,v))=body.split_once("MYMANGALIST_READER = ") else{continue};
            ("pageUrls",v)
        }else{("images",body)};
        let json=serde_json::Deserializer::from_str(data).into_iter::<Value>().next().ok_or(INVALID)?.map_err(|_|INVALID)?;
        return json[field].as_array().ok_or(INVALID)?.iter().map(|v|absolute(key,v.as_str().ok_or(INVALID)?)).collect();
    }
    Err(INVALID.into())
}

fn chapter_groups(key:&str)->Reply<Vec<ChapterRow>>{
    let permalink=first(&document(key)?,"#chapterGroups")?.attr("data-title-permalink").ok_or(INVALID)?;
    let mut offset=0;
    let mut rows=vec![];
    for _ in 0..12{
        let url=format!("{BASE}/api/titles/chapters.php?permalink={}&offset={offset}&limit=50",encode(&permalink));
        let data:Value=serde_json::from_str(&get(&url)?).map_err(|_|INVALID)?;
        for c in data["group"]["items"].as_array().ok_or(INVALID)?{
            let href=c["href"].as_str().ok_or(INVALID)?;
            let mut row=chapter(link(BASE,href)?,c["label"].as_str().ok_or(INVALID)?.into())?;
            row.date_upload=c["published_date"].as_str().and_then(|s|utilities::date(s).ok());
            rows.push(row);
        }
        if !data["has_more"].as_bool().ok_or(INVALID)?{rows.reverse();return Ok(rows);}
        offset=data["next_offset"].as_u64().filter(|n|*n>offset).ok_or(INVALID)?;
    }
    Err(LIMIT.into())
}

fn dash_cover(value:Option<&str>)->Option<String>{
    let url=absolute("https://cdn.manhwa18dash.com/",value?).ok()?;
    let host=origin(&url).ok()?;
    (host==SITE || host=="https://cdn.manhwa18dash.com").then_some(url)
}

fn dash_catalog(listing:&str,q:&str,f:&[FilterValue])->Reply<BookPage>{
    let data:Value=serde_json::from_str(&get(&format!("{BASE}/data.json"))?).map_err(|_|INVALID)?;
    let query=q.trim().to_lowercase();
    let status=field(f,"status");
    let normalize=|s:&str|s.trim().to_lowercase().replace(' ',"-");
    let selected:Vec<_>=field(f,"genres").split(',').map(normalize).filter(|s|!s.is_empty()).collect();
    let mut series:Vec<_>=data["series"].as_array().ok_or(INVALID)?.iter().filter(|v|{
        (matches!(status,""|"-") || v["status"].as_str().is_some_and(|s|s.eq_ignore_ascii_case(status)))
            && selected.iter().all(|wanted|v["genres"].as_array().into_iter().flatten()
                .filter_map(Value::as_str).any(|name|normalize(name)==*wanted))
            && ["title","alt_titles","author"].iter().any(|&k|v[k].as_str().is_some_and(|s|s.to_lowercase().contains(&query)))
    }).collect();
    let order=if listing=="search"{field(f,"sort")}else{listing};
    if order!="newest"{
        let stats:Value=serde_json::from_str(&get(&format!("{BASE}/upload.php?fetch=all_data"))?).map_err(|_|INVALID)?;
        let record=|v:&Value|&stats[v["slug"].as_str().unwrap_or_default()];
        if order=="latest"{
            series.sort_by_cached_key(|v|std::cmp::Reverse((record(v)["stats"]["last_update"].as_str().unwrap_or_default().to_owned(),
                record(v)["chapters"].as_array().map_or(0,Vec::len))));
        }else{series.sort_by_key(|v|std::cmp::Reverse(record(v)["stats"]["views"].as_u64().unwrap_or_default()));}
    }
    let mut books=vec![];
    for v in series{
        let slug=v["slug"].as_str().ok_or(INVALID)?;
        books.push(BookItem{key:link(BASE,&format!("/manga/{slug}"))?,title:v["title"].as_str().ok_or(INVALID)?.into(),
            author:v["author"].as_str().filter(|s|*s!="Unknown Author").map(str::to_owned),cover_url:dash_cover(v["cover"].as_str())});
    }
    Ok(BookPage{books,has_next_page:false})
}
