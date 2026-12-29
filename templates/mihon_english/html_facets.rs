// SPDX-License-Identifier: Apache-2.0
// Keiyoushi extensions-source 79b9d048, src/en/{weebcentral,manhwa18,
// manhwa210,manhwalike}. Licensing and exact revision in each guest NOTICE.

const LIKE_GENRES:&[&str]=&[
    "All","Action","Adaptation","Adult","Adventure","Boy love","Comedy","Comic","Cooking",
    "Crime","Doujinshi","Drama","Ecchi","Fantasy","Full Color","Game","Gender Bender",
    "Harem","Historical","Horror","Isekai","Josei","Magic","Manga","Manhua","Manhwa",
    "Martial Arts","Mature","Mecha","Medical","Mystery","NTR","Oneshot","Psychological",
    "Reincarnation","Romance","School life","Sci-fi","Seinen","Shoujo","Shoujo ai",
    "Shounen","Shounen ai","Slice Of Life","Smut","Soft Yaoi","Soft Yuri","Sports",
    "Super Power","Supernatural","SURVIVAL","Time travel","Tragedy","Villainess",
    "Webtoon","Webtoons","Yaoi"
];

const M18_GENRES:&[(&str,&str)]=&[
    ("Adult","4"),("Doujinshi","9"),("Harem","17"),("Manga","24"),("Manhwa","26"),
    ("Mature","28"),("NTR","33"),("Romance","36"),("Webtoon","57"),("Action","59"),
    ("Comedy","60"),("BL","61"),("Horror","62"),("Raw","63"),("Uncensore","64"),
    ("Art","65"),("M18Scan","66"),("Drama","68"),("Supernatural","128"),("Seinen","160"),
    ("Borderline H","161"),("Full Color","162"),("Slice of Life","163"),("Smut","164"),
    ("Uncensored","165"),("Webtoons","166"),("Explicit Sex","167"),("Cohabitation","168"),
    ("Delinquents","169"),("Fetish","170"),("Nudity","171"),("Sexual Abuse","172"),
    ("Sexual Content","173"),("Fantasy","174"),("Ghosts","175"),("Historical","176"),
    ("School Life","177"),("Psychological","178"),("Incest","179"),("Japanese Webtoons","180"),
    ("Coworkers","181"),("Salaryman","182"),("Siblings","183"),("Work Life","184"),
    ("Gyaru","185"),("Based on Another Work","186"),("Demons","187"),("Crime","188"),
    ("Mystery","189"),("Reverse Harem","190"),("Adventure","191"),("Isekai","192"),
    ("Magic","193"),("Thriller","194"),("Time Travel","195"),("Reincarnation","196"),
    ("Sports","197"),("Medical","198"),("Sci Fi","199"),("AI Art","200"),
    ("Animal Characteristics","201"),("Monster Girls","202"),("Violence","203"),
    ("Collection of Stories","204"),("Ecchi","205"),("Monsters","206"),("Survival","207")
];

const WEEB_TAGS:&[&str]=&[
    "Action","Adult","Adventure","Comedy","Doujinshi","Drama","Ecchi","Fantasy",
    "Gender Bender","Harem","Hentai","Historical","Horror","Isekai","Josei","Lolicon",
    "Martial Arts","Mature","Mecha","Mystery","Psychological","Romance","School Life",
    "Sci-fi","Seinen","Shotacon","Shoujo","Shoujo Ai","Shounen","Shounen Ai",
    "Slice of Life","Smut","Sports","Supernatural","Tragedy","Yaoi","Yuri","Other"
];
const WEEB_STATUS:&[&str]=&["Ongoing","Complete","Hiatus","Canceled"];
const WEEB_TYPE:&[&str]=&["Manga","Manhwa","Manhua","OEL"];
const WEEB_SORT:&[&str]=&["Best Match","Alphabet","Popularity","Subscribers","Recently Added","Latest Updates"];
const YES_NO:&[&str]=&["Any","True","False"];

fn words(id:&str,label:&str)->FilterDef{
    FilterDef::Text{id:id.into(),label:label.into()}
}

include!("directory.rs");
include!("html_forms.rs");

fn search_controls()->Option<Vec<FilterDef>>{
    if let Some(options)=form_options(){return Some(options);}
    let list=match SLUG {
        "mangafox"|"mangahere"|"mangademon"|"mangatown"=>directory_options(),
        "manhwalike"=>vec![choice("genre","Genre",LIKE_GENRES)],
        "manhwa18dash"=>vec![choice("sort","Order",&["popular","latest","newest"]),
            choice("status","Status",&["-","ongoing","completed"]),
            words("genres","Include all genres (comma-separated names)")],
        "manhwa210"=>vec![
            choice("sort","Sort",&["Popular","Update","Newest","Oldest","A-Z","Z-A"]),
            choice("by","Search by",&["Name","Artist","Doujinshi"]),
            words("accept","Include genres (comma-separated names)"),
            words("reject","Exclude genres (comma-separated names)")
        ],
        "manhwa18"=>{
            let mut genres=vec!["All"];
            genres.extend(M18_GENRES.iter().map(|p|p.0));
            vec![choice("sort","Order",&["Latest update","New manhwa","Most view","Most like","A - Z","Z - A"]),
                choice("status","Status",&["All","Ongoing","On hold","Completed"]),
                choice("genre","Genre",&genres),words("more","Additional genres (comma-separated names)")]
        }
        "weebcentral"=>{
            let mut out=vec![choice("sort","Sort",WEEB_SORT),
                choice("order","Sort order",&["Descending","Ascending"]),
                choice("official","Official translation",YES_NO),choice("anime","Anime adaptation",YES_NO),
                choice("adult","Adult content",YES_NO),words("author","Author (case-sensitive)")];
            for (group,list) in [("status",WEEB_STATUS),("type",WEEB_TYPE)] {
                for (i,name) in list.iter().enumerate() {
                    out.push(FilterDef::Toggle{id:format!("{group}-{i}"),label:name.to_string(),default:false});
                }
            }
            for (i,name) in WEEB_TAGS.iter().enumerate(){
                out.push(choice(&format!("tag-{i}"),name,&["-","Include","Exclude"]));
            }
            out
        }
        _=>return None
    };
    Some(list)
}

fn weeb_search(q:&str,n:u32,f:&[FilterValue])->String{
    let term=q.replace(['!','#',':','(',')',',','-']," ");
    let mut url=format!("{BASE}/search/data?text={}",encode(term.trim()));
    for (id,values) in [("sort",WEEB_SORT),("order",&["Descending","Ascending"][..]),
        ("official",YES_NO),("anime",YES_NO),("adult",YES_NO)] {
        let v=field(f,id);
        let value=if values.contains(&v){v}else{values[0]};
        url.push_str(&format!("&{id}={}",encode(value)));
    }
    let author=field(f,"author");
    if !author.is_empty(){url.push_str(&format!("&author={}",encode(author)));}
    for (group,list) in [("status",WEEB_STATUS),("type",WEEB_TYPE)] {
        for (i,name) in list.iter().enumerate() {
            if field(f,&format!("{group}-{i}"))=="true" {
                url.push_str(&format!("&included_{group}={}",encode(name)));
            }
        }
    }
    for (i,name) in WEEB_TAGS.iter().enumerate(){
        let kind=match field(f,&format!("tag-{i}")){
            "Include"=>"included_tag","Exclude"=>"excluded_tag",_=>continue
        };
        url.push_str(&format!("&{kind}={}",encode(name)));
    }
    format!("{url}&limit=32&offset={}&display_mode=Full%20Display",(n-1)*32)
}

fn genre_ids(raw:&str,genres:&[(String,String)])->Reply<Vec<String>>{
    let mut ids=vec![];
    for value in raw.split(',').map(str::trim).filter(|s|!s.is_empty()){
        let (_,id)=genres.iter().find(|(label,_)|label.eq_ignore_ascii_case(value)).ok_or(INVALID)?;
        if !ids.contains(id){ids.push(id.clone());}
    }
    Ok(ids)
}

fn search_route(q:&str,n:u32,f:&[FilterValue])->Reply<Option<String>>{
    if let Some(route)=form_route(q,n,f)?{return Ok(Some(route));}
    let url=match SLUG {
        "mangafox"|"mangahere"|"mangademon"|"mangatown"=>directory_search(q,n,f),
        "weebcentral"=>weeb_search(q,n,f),
        "manhwalike" if q.is_empty()=>{
            let name=field(f,"genre");
            if name=="All" || name.is_empty(){format!("{BASE}/top-manga?page={n}")}
            else if LIKE_GENRES.contains(&name){
                format!("{BASE}/manhwa-genre/{}?page={n}",name.to_ascii_lowercase().replace(' ',"-"))
            }else{return Err(INVALID.into());}
        }
        "manhwa18"=>{
            let sort=match field(f,"sort"){"New manhwa"=>"new","Most view"=>"top","Most like"=>"like",
                "A - Z"=>"az","Z - A"=>"za",_=>"update"};
            let status=match field(f,"status"){"Ongoing"=>1,"On hold"=>2,"Completed"=>3,_=>0};
            let mut url=format!("{BASE}/tim-kiem?sort={sort}&page={n}");
            if !q.is_empty(){url.push_str(&format!("&q={}",encode(q)));}
            if status!=0{url.push_str(&format!("&status={status}"));}
            let mut names=field(f,"more").to_string();
            let primary=field(f,"genre");
            if !matches!(primary,""|"All"){names.push(',');names.push_str(primary);}
            if !names.is_empty(){
                let genres:Vec<_>=M18_GENRES.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect();
                let ids=genre_ids(&names,&genres)?;
                if !ids.is_empty(){url.push_str(&format!("&accept_genres={}",encode(&ids.join(","))));}
            }
            url
        }
        "manhwa210"=>{
            let sort=match field(f,"sort"){"Update"=>"-updated_at","Newest"=>"-created_at",
                "Oldest"=>"created_at","A-Z"=>"name","Z-A"=>"-name",_=>"-views"};
            let by=match field(f,"by"){"Artist"=>"artist","Doujinshi"=>"doujinshi",_=>"name"};
            let mut url=format!("{BASE}/search?sort={sort}&page={n}");
            if !q.is_empty(){url.push_str(&format!("&filter%5B{by}%5D={}",encode(q)));}
            if !field(f,"accept").is_empty() || !field(f,"reject").is_empty(){
                let mut genres=vec![];
                for row in document(&format!("{BASE}/search"))?.select("label")? {
                    let Some(action)=row.attr("@click") else{continue};
                    let Some((id,_))=action.split_once("toggleGenre('").and_then(|p|p.1.split_once("')")) else{continue};
                    if (1..=16).contains(&id.len()) && id.bytes().all(|b|b.is_ascii_digit()){
                        genres.push((row.text().trim().to_owned(),id.into()));
                    }
                }
                let accept=genre_ids(field(f,"accept"),&genres)?;
                let reject=genre_ids(field(f,"reject"),&genres)?;
                if accept.iter().any(|v|reject.contains(v)){return Err(INVALID.into());}
                for (op,ids) in [("accept",accept),("reject",reject)]{
                    if !ids.is_empty(){url.push_str(&format!("&filter%5B{op}_genres%5D={}",encode(&ids.join(","))));}
                }
            }
            url
        }
        _=>return Ok(None)
    };
    Ok(Some(url))
}
