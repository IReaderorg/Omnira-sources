// SPDX-License-Identifier: Apache-2.0
// Public HTML filters from Keiyoushi 79b9d048. See individual guest notices.
// Match supplied labels against the site's current public form. Only send
// named options, and never take a destination URL from a filter value.

const BOLT_GENRES:&[&str]=&[
    "Action","Adventure","Cars","Comedy","Dementia","Demons","Doujinshi","Drama","Ecchi",
    "Fantasy","Game","Gender Bender","Harem","Historical","Horror","Isekai","Josei","Kids",
    "Magic","Martial Arts","Mecha","Military","Music","Mystery","Parody","Police",
    "Psychological","Romance","Samurai","School","Sci-Fi","Seinen","Shoujo","Shoujo Ai",
    "Shounen","Shounen Ai","Slice of Life","Space","Sports","Supernatural","Super Power",
    "Thriller","Tragedy","Vampire","Yaoi","Yuri"
];

fn form_options()->Option<Vec<FilterDef>>{
    let genres=||words("genres","Genres (comma-separated names)");
    let status=||choice("status","Status",&["Any","Ongoing","Completed","Hiatus"]);
    Some(match SLUG{
        "mangacherri"=>vec![words("genre","Genre name"),status(),
            choice("sort","Order",&["Recently updated","Newly added","Most viewed","Most chapters","Title A–Z","Title Z–A"])],
        "manhwax"=>vec![words("genre","Genre name"),choice("sort","Sort",&["Popular","Latest","Top Rated"])],
        "kaliscansorg"=>vec![genres(),choice("status","Status",&["All","On-going","Completed"]),
            choice("sort","Order by",&["Views","Updated","Name A-Z"])],
        "keroscans"=>vec![genres(),words("tags","Tags (comma-separated names)"),
            choice("status","Status",&["Any","Ongoing","Completed","Hiatus","Cancelled"]),
            choice("demographic","Demographic",&["Any","Josei","Seinen","Shoujo","Shounen"]),
            words("year","Release year"),choice("format","Format",&["Any","Serialized","One-Shot"]),
            choice("rating","Content rating",&["Any","Unrated","All Ages","Teen","Mature","Adult"]),
            choice("sort","Order",&["Latest updated","Recently added","Most popular","Title A-Z","Title Z-A","Release year"])],
        "mangabolt"=>{
            let mut options=vec![choice("sort","Order",&["Title A-Z","Newest added","Recently updated"]),
                choice("status","Status",&["All","Publishing","Ongoing","Finished","On hiatus","Discontinued"]),
                choice("type","Type",&["All","Manga","Manhua","Doujinshi","One-shot","Novel","OEL","Unknown"])];
            for (i,name) in BOLT_GENRES.iter().enumerate(){
                options.push(FilterDef::Toggle{id:format!("genre-{i}"),label:name.to_string(),default:false});
            }
            options
        }
        "manhuaplustop"=>vec![genres(),words("excluded","Exclude genres (comma-separated names)"),
            words("min","Chapter count option"),words("status","Status option"),words("gender","Audience option"),
            words("sort","Order by")],
        "mangastash"=>vec![words("list","Trending Now or collection name"),words("sort","Order by"),
            words("facets","Browse options (group = name, comma-separated)")],
        _=>return None
    })
}

fn parameter(url:&mut String,key:&str,value:&str){
    url.push(if url.contains('?'){'&'}else{'?'});
    url.push_str(&format!("{}={}",encode(key),encode(value)));
}

fn value_named(root:&Node,selector:&str,name:&str)->Reply<String>{
    for option in root.select(selector)?{
        if option.text().trim().eq_ignore_ascii_case(name){
            return option.attr("value").ok_or_else(||INVALID.into());
        }
    }
    Err(INVALID.into())
}

fn checked_boxes(root:&Node,raw:&str,selector:&str,caption:&str,url:&mut String,key:&str)->Reply<()>{
    let labels=root.select(selector)?;
    for term in raw.split(',').map(str::trim).filter(|v|!v.is_empty()){
        let mut found=false;
        for label in &labels{
            if text(label,caption)?.is_some_and(|s|s.eq_ignore_ascii_case(term)){
                parameter(url,key,&first(label,"input")?.attr("value").ok_or(INVALID)?);
                found=true;
                break;
            }
        }
        if !found{return Err(INVALID.into());}
    }
    Ok(())
}

fn named_query(raw:&str,key:&str)->Reply<String>{
    let (_,tail)=raw.split_once('?').ok_or(INVALID)?;
    let value=tail.split('&').filter_map(|s|s.split_once('=')).find(|p|p.0==key).ok_or(INVALID)?.1;
    if value.is_empty() || value.len()>96 || !value.bytes().all(|v|v.is_ascii_alphanumeric() || v==b'-' || v==b'_'){
        return Err(INVALID.into());
    }
    Ok(value.into())
}

fn stash_route(n:u32,f:&[FilterValue])->Reply<String>{
    let list=field(f,"list");
    if !list.is_empty(){
        if n!=1{return Err(LIMIT.into());}
        if list.eq_ignore_ascii_case("Trending Now"){return Ok(format!("{BASE}/trending/"));}
        let root=format!("{BASE}/collections/");
        for row in document(&root)?.select("a.collection-card")?{
            if text(&row,"h3")?.is_some_and(|s|s.eq_ignore_ascii_case(list)){
                let target=href(&row,".",&root)?;
                let tail=path(&target)?.trim_matches('/');
                return Ok(format!("{BASE}/{tail}/"));
            }
        }
        return Err(INVALID.into());
    }
    let mut url=format!("{BASE}/browse/");
    let sort=field(f,"sort");
    let options=field(f,"facets");
    if sort.is_empty() && options.is_empty(){parameter(&mut url,"sort","popular-month");}
    else{
        let doc=document(&url)?;
        let order=if sort.is_empty(){"popular-month".into()}else{
            named_query(&value_named(&doc,"select.sort-select option",sort)?,"sort")?
        };
        parameter(&mut url,"sort",&order);
        let sections=doc.select("#browse-form .filter-section")?;
        let mut single=std::collections::BTreeSet::new();
        for pair in options.split(',').map(str::trim).filter(|s|!s.is_empty()){
            let (section,option)=pair.split_once('=').ok_or(INVALID)?;
            let mut found=false;
            for group in &sections{
                if !text(group,"h3")?.is_some_and(|s|s.eq_ignore_ascii_case(section.trim())){continue;}
                if group.select("input[name]")?.len()<2{continue;}
                for row in group.select(":has(> input[name])")?{
                    if !row.text().trim().eq_ignore_ascii_case(option.trim()){continue;}
                    let input=first(&row,"input[name]")?;
                    let key=input.attr("name").ok_or(INVALID)?;
                    let base=key.trim_end_matches("[]");
                    if base.is_empty() || !base.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_')
                        || matches!(base,"page"|"sort") || (!key.ends_with("[]") && !single.insert(key.clone())){
                        return Err(INVALID.into());
                    }
                    let value=input.attr("value").ok_or(INVALID)?;
                    if !value.is_empty(){parameter(&mut url,&key,&value);}
                    found=true;
                    break;
                }
                if found{break;}
            }
            if !found{return Err(INVALID.into());}
        }
    }
    if n>1{parameter(&mut url,"page",&n.to_string());}
    Ok(url)
}

fn form_route(q:&str,n:u32,f:&[FilterValue])->Reply<Option<String>>{
    let status=field(f,"status");
    let sort=field(f,"sort");
    let genre=field(f,"genre");
    let genres=field(f,"genres");
    let mut url=match SLUG{
        "mangastash" if q.is_empty()=>return stash_route(n,f).map(Some),
        "mangacherri"=>format!("{BASE}/manga"),
        "manhwax"=>format!("{BASE}/manga-list"),
        "kaliscansorg"|"mangabolt"=>format!("{BASE}/search"),
        "keroscans"=>format!("{BASE}/{}",if q.chars().count()<3{"series"}else{"search"}),
        "manhuaplustop" if q.is_empty()=>format!("{BASE}/filter/{n}/"),
        _=>return Ok(None)
    };
    if !q.is_empty() && !(SLUG=="keroscans" && q.chars().count()<3){parameter(&mut url,"q",q);}
    match SLUG {
        "mangacherri"=>{
            if !genre.is_empty(){
                let doc=document(&format!("{BASE}/manga"))?;
                let value=value_named(&doc,"form.cherri-filter select[name=genre] option",genre)?;
                parameter(&mut url,"genre",&value);
            }
            if matches!(status,"Ongoing"|"Completed"|"Hiatus"){parameter(&mut url,"status",&status.to_ascii_lowercase());}
            parameter(&mut url,"sort",match sort{
                "Newly added"=>"added","Most viewed"=>"popular","Most chapters"=>"chapters",
                "Title A–Z"=>"title","Title Z–A"=>"title_desc",_=>"updated"
            });
        }
        "manhwax"=>{
            if !genre.is_empty(){
                let mut picked=None;
                for row in document(&format!("{BASE}/tags"))?.select("a.tag-card")?{
                    if text(&row,"span")?.is_some_and(|s|s.eq_ignore_ascii_case(genre)){
                        picked=Some(named_query(&row.attr("href").ok_or(INVALID)?,"genre")?);
                        break;
                    }
                }
                parameter(&mut url,"genre",&picked.ok_or(INVALID)?);
            }
            if sort!="Latest"{parameter(&mut url,"sort",if sort=="Top Rated"{"rating"}else{"popular"});}
        }
        "kaliscansorg"=>{
            let order=match sort{"Updated"=>"updated_at","Name A-Z"=>"name",_=>"views"};
            let status=match status{"On-going"=>"ongoing","Completed"=>"completed",_=>"all"};
            if q.is_empty() && genres.is_empty() && status=="all"{
                let listing=match order{"updated_at"=>"latest","name"=>"az-list",_=>"popular"};
                return Ok(Some(format!("{BASE}/{listing}?page={n}")));
            }
            if q.is_empty(){parameter(&mut url,"q","");}
            if !genres.is_empty(){
                let doc=document(&format!("{BASE}/search"))?;
                checked_boxes(&doc,genres,"#search-form-large label:has(input[name='genre[]'])",".radio__label",&mut url,"genre[]")?;
            }
            parameter(&mut url,"status",status);
            parameter(&mut url,"sort",order);
        }
        "mangabolt"=>{
            for (i,name) in BOLT_GENRES.iter().enumerate(){
                if field(f,&format!("genre-{i}"))=="true"{parameter(&mut url,"genre[]",name);}
            }
            if matches!(status,"Publishing"|"Ongoing"|"Finished"|"On hiatus"|"Discontinued"){
                let value=if status=="Ongoing"{status.into()}else{status.to_ascii_lowercase()};
                parameter(&mut url,"status",&value);
            }
            let kind=field(f,"type");
            if matches!(kind,"Manga"|"Manhua"|"Doujinshi"|"One-shot"|"Novel"|"OEL"|"Unknown"){
                parameter(&mut url,"type",&kind.to_ascii_lowercase());
            }
            parameter(&mut url,"sort",match sort{"Newest added"=>"newest","Recently updated"=>"updated",_=>"title"});
        }
        "keroscans"=>{
            let tags=field(f,"tags");
            let year=field(f,"year");
            if !genres.is_empty() || !tags.is_empty() || !year.is_empty(){
                let doc=document(&format!("{BASE}/series"))?;
                let dialog=first(&doc,"dialog[aria-labelledby='filters-title']")?;
                checked_boxes(&dialog,genres,"label:has(input[name='genre[]'])",".",&mut url,"genre[]")?;
                checked_boxes(&dialog,tags,"label:has(input[name='tag[]'])",".",&mut url,"tag[]")?;
                if !year.is_empty(){parameter(&mut url,"year",&value_named(&dialog,"select[name=year] option",year)?);}
            }
            for key in ["status","demographic","format","rating"]{
                let value=field(f,key);
                if matches!(value,"Any"|""){continue;}
                let wire=match value{"Serialized"=>value.into(),"One-Shot"=>"one_shot".into(),_=>value.to_ascii_lowercase().replace(' ',"_")};
                parameter(&mut url,key,&wire);
            }
            parameter(&mut url,"sort",match sort{
                "Recently added"=>"added","Most popular"=>"popular","Title A-Z"=>"title_asc",
                "Title Z-A"=>"title_desc","Release year"=>"year",_=>"latest"
            });
        }
        "manhuaplustop"=>{
            let doc=document(&format!("{BASE}/filter"))?;
            let rows=doc.select(".genre-item:has(span[data-id])")?;
            for (param,raw) in [("genres",genres),("notGenres",field(f,"excluded"))]{
                let mut ids=vec![];
                for term in raw.split(',').map(str::trim).filter(|s|!s.is_empty()){
                    let row=rows.iter().find(|r|r.text().trim().eq_ignore_ascii_case(term)).ok_or(INVALID)?;
                    ids.push(first(row,"span[data-id]")?.attr("data-id").ok_or(INVALID)?);
                }
                parameter(&mut url,param,&ids.join(","));
            }
            for (id,selector,wire) in [("min","#select-minchapter option","chapter_count"),
                ("status","#select-status option","status"),("gender","#select-gender option","sex"),("sort","#select-sort option","sort")]{
                let label=field(f,id);
                let options=doc.select(selector)?;
                let selected=if label.is_empty(){
                    options.iter().find(|row|id=="sort" && row.attr("value").as_deref()==Some("views")).or(options.first())
                }else{options.iter().find(|row|row.text().trim().eq_ignore_ascii_case(label))};
                let value=selected.and_then(|row|row.attr("value")).ok_or(INVALID)?;
                parameter(&mut url,wire,&value);
            }
            return Ok(Some(url));
        }
        _=>return Err(UNSUPPORTED.into())
    }
    if n>1 || !matches!(SLUG,"mangacherri"|"manhwax"){parameter(&mut url,"page",&n.to_string());}
    Ok(Some(url))
}
