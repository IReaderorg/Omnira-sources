// SPDX-License-Identifier: Apache-2.0
// Keiyoushi 79b9d048. Keep dynamic option requests out of schema discovery.
const STONE:&[&str]=&[
    "Action","Adaptation","Adult","Adventure","Comedy","Demons","Drama","Ecchi",
    "Fantasy","Gender Bender","Gore","Harem","Historical","Horror","Isekai","Josei",
    "Magic","Martial Arts","Mature","Mecha","Military","Monsters","Mystery","Post-Apocalyptic",
    "Psychological","Romance","School Life","Sci-Fi","Seinen","Shoujo","Shoujo Ai",
    "Shounen","Shounen Ai","Slice of Life","Smut","Sports","Supernatural","Thriller",
    "Tragedy","Video Games","Webtoons","Wuxia","Yaoi","Yuri"
];
const PARADISE:&[&str]=&[
    "Action","Adult","Adventure","Campus","Comedy","Contemporary","Drama",
    "Ecchi","Fantasy","Historical","Mature","Mystery","Omegaverse",
    "Psychological","Romance","Sci-Fi","Seinen","Shounen Ai","Smut",
    "Supernatural","Webtoons","Workplace","Yaoi"
];

fn work_link(key:&str)->Reply<BookDetails>{
    if SLUG=="luxmanga" {
        let (prefix,tail)=path(key)?.split_once('/').ok_or(DENIED)?;
        let part=segment(tail.split('/').next().ok_or(DENIED)?)?;
        let route=match prefix{
            "series"=>format!("resolve/work/{part}"),
            "reader"=>format!("chapters/{part}"),
            _=>return Err(DENIED.into())
        };
        let work=id(&api(&route)?["work_id"])?;
        return details(&format!("{BASE}/series/{work}"));
    }
    if matches!(SLUG,"stonescape"|"paradisescans"|"magusmanga"){
        let slug=path(key)?.strip_prefix("series/").and_then(|s|s.split('/').next()).ok_or(DENIED)?;
        return details(&format!("{BASE}/series/{}",segment(slug)?));
    }
    details(key)
}

fn genre_field(multiple:bool)->FilterDef{
    FilterDef::Text{id:"genres".into(),label:if multiple{"Genres (comma-separated names)"}else{"Genre name"}.into()}
}

fn static_genres()->Vec<FilterDef>{
    let mut fields=if SLUG=="stonescape" {
        vec![choice("status","Status",&["All","ongoing","completed","hiatus"])]
    }else{
        vec![choice("sort","Order",&["latest_chapter","sales","created_at","rating","title"]),
            choice("status","Status",&["All","ongoing","completed"]),
            choice("type","Type",&["All","Manga / Manhwa"])]
    };
    for (index,name) in (if SLUG=="stonescape"{STONE}else{PARADISE}).iter().enumerate(){
        fields.push(FilterDef::Toggle{id:format!("genre-{index}"),label:name.to_string(),default:false});
    }
    fields
}

fn genre_codes(names:&str)->Reply<Vec<String>>{
    if names.is_empty(){return Ok(vec![]);}
    let options=match SLUG{
        "inkora"=>api("genres")?["genres"].take(),
        "magusmanga"=>api("v1/series/genres")?,
        "mangade"=>api("genres?size=500")?["data"]["genres"].take(),
        "luxmanga"=>api("genres")?["data"].take(),
        _=>return Err(UNSUPPORTED.into())
    };
    let candidates=array(&options)?;
    let mut values=vec![];
    for name in names.split(',').map(str::trim).filter(|s|!s.is_empty()){
        let key=if SLUG=="luxmanga"{"name_en"}else{"name"};
        let row=candidates.iter().find(|v|v[key].as_str().is_some_and(|s|s.eq_ignore_ascii_case(name))
            && (SLUG!="luxmanga" || v["work_count"].as_u64().unwrap_or_default()>0)).ok_or(INVALID)?;
        let value=id(&row[if SLUG=="mangade"{"id"}else{"slug"}])?;
        if !values.contains(&value){values.push(value);}
    }
    if matches!(SLUG,"luxmanga"|"magusmanga") && values.len()!=1{return Err(INVALID.into());}
    Ok(values)
}

fn query_options(route:&mut String,n:u32,q:&str,f:&[FilterValue])->Reply<()>{
    let genres=field(f,"genres");
    match SLUG{
        "luxmanga" if q.is_empty() && !genres.is_empty()=>{
            let codes=genre_codes(genres)?;
            *route=format!("genres/{}/works?limit=20&page={n}",codes.first().ok_or(INVALID)?);
        }
        "magusmanga" if q.is_empty()=>{
            for param in ["status","type"]{
                let raw=field(f,param);
                if !matches!(raw,""|"All"){add(route,param,&raw.to_ascii_uppercase().replace(' ',"_"));}
            }
            if !genres.is_empty(){add(route,"genre",&genre_codes(genres)?.join(","));}
        }
        "mangade"=>{
            add(route,"comic_status",match field(f,"status"){
                "Completed"=>"1","Releasing"=>"2","On Hiatus"=>"3",_=>""
            });
            add(route,"category",field(f,"category"));
            add(route,"year",field(f,"year"));
            add(route,"min_chapter_count",field(f,"min"));
            for value in genre_codes(genres)?{add(route,"genres%5B%5D",&value);}
        }
        "inkora"=>{
            for param in ["types","status","demographics"]{add(route,param,field(f,param));}
            if !genres.is_empty(){
                add(route,"genres",&genre_codes(genres)?.join(","));
                add(route,"genres_mode","and");
            }
        }
        "paradisescans"|"stonescape"=>{
            let options=if SLUG=="stonescape"{STONE}else{PARADISE};
            add(route,"status",field(f,"status"));
            if SLUG=="paradisescans" && field(f,"type")=="Manga / Manhwa"{add(route,"type","manga");}
            let mut selected=vec![];
            for (index,&name) in options.iter().enumerate(){
                if field(f,&format!("genre-{index}"))!="true"{continue;}
                selected.push(if SLUG=="paradisescans"{name.to_string()}
                    else if name=="Video Games"{"video-games".into()}else{name.to_ascii_lowercase().replace(' ',"")});
            }
            add(route,"genres",&selected.join(","));
        }
        "kodansha"=>for param in ["release_status","tags"]{add(route,param,field(f,param));},
        _=>{}
    }
    Ok(())
}
