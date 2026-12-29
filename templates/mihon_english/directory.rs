// SPDX-License-Identifier: Apache-2.0
// Keiyoushi 79b9d048, src/en/{mangafox,mangahere,mangatown,mangademon}.
// Equal labels do not imply equal wire IDs. The arrays are in API ID order.

const FOX_GENRES:&[&str]=&[
    "Action","Adventure","Comedy","Drama","Fantasy","Martial Arts","Shounen","Horror",
    "Supernatural","Harem","Psychological","Romance","School Life","Shoujo","Mystery",
    "Sci-fi","Seinen","Tragedy","Ecchi","Sports","Slice of Life","Mature","Shoujo Ai",
    "Webtoons","Doujinshi","One Shot","Smut","Yaoi","Josei","Historical","Shounen Ai",
    "Gender Bender","Adult","Yuri","Mecha","Lolicon","Shotacon"
];
const HERE_GENRES:&[&str]=&[
    "Action","Adventure","Comedy","Fantasy","Historical","Horror","Martial Arts","Mystery",
    "Romance","Shounen Ai","Supernatural","Drama","Shounen","School Life","Shoujo",
    "Gender Bender","Josei","Psychological","Seinen","Slice of Life","Sci-fi","Ecchi",
    "Harem","Shoujo Ai","Yuri","Mature","Tragedy","Yaoi","Doujinshi","Sports","Adult",
    "One Shot","Smut","Mecha","Shotacon","Lolicon","Webtoons"
];
const DEMON_GENRES:&[&str]=&[
    "Action","Adventure","Comedy","Drama","Fantasy","Martial Arts","Shounen","Horror",
    "Supernatural","Harem","Psychological","Romance","School Life","Shoujo","Mystery",
    "Sci-fi","Seinen","Tragedy","Ecchi","Sports","Slice of Life","Mature","Shoujo Ai",
    "Webtoons","Doujinshi","One Shot","Smut","Historical","Shounen Ai","Gender Bender",
    "Josei","Mecha","Isekai","Cooking"
];
const TOWN_GENRES:&[&str]=&[
    "4 Koma","Action","Adventure","Comedy","Cooking","Doujinshi","Drama","Ecchi","Fantasy",
    "Gender Bender","Harem","Historical","Horror","Martial Arts","Mature","Mecha","Music",
    "Mystery","One Shot","Psychological","Reverse Harem","Romance","School Life","Sci Fi",
    "Shotacon","Slice Of Life","Smut","Sports","Supernatural","Suspense","Tragedy",
    "Vampire","Webtoons","Youkai"
];
const DEMOGRAPHIC:&[&str]=&["All","Shounen","Seinen","Shoujo","Yaoi","Shoujo Ai","Josei","Shounen Ai","Yuri"];
const REGION:&[&str]=&["Any","Japanese Manga","Korean Manhwa","Chinese Manhua","European Manga","American Manga","Hong Kong Manga","Other Manga"];
const METHODS:&[&str]=&["Contains","Begins with","Ends with"];

fn directory_options()->Vec<FilterDef>{
    let mut options=vec![];
    match SLUG{
        "mangademon"=>{
            options.push(choice("status","Status",&["All","Ongoing","Completed"]));
            options.push(choice("order","Order",&["Top Views","A To Z"]));
        }
        "mangatown"=>{
            options.push(choice("name_method","Title match",METHODS));
            options.push(choice("demographic","Demographic",DEMOGRAPHIC));
            options.push(choice("status","Status",&["All","Ongoing","Completed"]));
        }
        "mangafox"|"mangahere"=>{
            if SLUG=="mangafox"{options.push(words("name","Name"));}
            options.push(choice("type","Type",REGION));
            options.push(choice("st","Completed series",&["Either","No","Yes"]));
        }
        _=>return options
    }
    if SLUG!="mangademon"{
        options.push(words("author","Author"));
        options.push(words("artist","Artist"));
        options.push(words("released","Release year"));
        if SLUG!="mangahere"{
            options.push(choice("author_method","Author match",METHODS));
            options.push(choice("artist_method","Artist match",METHODS));
            options.push(choice("released_method","Release year match",&["On","Before","After"]));
            options.push(choice("rating_method","Rating match",&["Is","Less than","More than"]));
        }
        options.push(match SLUG{
            "mangatown"=>choice("rating","Rating",&["Any","1","2","3","4","5"]),
            "mangafox"=>choice("rating","Rating",&["Any","0","1","2","3","4","5"]),
            _=>choice("rating","Minimum rating",&["0","1","2","3","4","5"])
        });
    }
    let genres=match SLUG{"mangademon"=>DEMON_GENRES,"mangatown"=>TOWN_GENRES,"mangafox"=>FOX_GENRES,_=>HERE_GENRES};
    for (i,name) in genres.iter().enumerate(){
        let id=format!("genre-{}",i+1);
        options.push(if SLUG=="mangademon"{FilterDef::Toggle{id,label:name.to_string(),default:false}}
            else{choice(&id,name,&["-","Include","Exclude"])});
    }
    options
}

fn directory_search(q:&str,n:u32,f:&[FilterValue])->String{
    let status=field(f,"status");
    if SLUG=="mangademon"{
        if !q.is_empty(){return format!("{BASE}/search.php?manga={}",encode(q));}
        let state=match status{"Ongoing"=>"ongoing","Completed"=>"completed",_=>"all"};
        let order=if field(f,"order")=="A To Z"{"NAME%20ASC"}else{"VIEWS%20DESC"};
        let mut url=format!("{BASE}/advanced.php?list={n}&status={state}&orderby={order}");
        for i in 1..=DEMON_GENRES.len(){
            if field(f,&format!("genre-{i}"))=="true"{url.push_str(&format!("&genre%5B%5D={i}"));}
        }
        return url;
    }
    let town=SLUG=="mangatown";
    let here=SLUG=="mangahere";
    let mut url=if town{format!("{BASE}/search?page={n}")}else{format!("{BASE}/search?title={}",encode(q))};
    let mut add=|key:&str,value:&str|url.push_str(&format!("&{}={}",encode(key),encode(value)));
    if town {
        let demographic=field(f,"demographic");
        if DEMOGRAPHIC[1..].contains(&demographic){add("demographic",&demographic.to_ascii_uppercase());}
        match status{"Ongoing"=>add("is_completed","0"),"Completed"=>add("is_completed","1"),_=>{}}
    }else{
        if here{add("page",&n.to_string());}else{add("name",field(f,"name"));}
        let region=REGION.iter().position(|s|*s==field(f,"type")).unwrap_or(0);
        add("type",&region.to_string());
        add("st",match field(f,"st"){"No"=>"1","Yes"=>"2",_=>"0"});
    }
    for key in ["name","author","artist","released","rating"]{
        if !town && key=="name"{continue;}
        let mut value=if key=="name"{q}else{field(f,key)};
        if key=="rating" && !matches!(value,"0"|"1"|"2"|"3"|"4"|"5"){value=if here{"0"}else{""};}
        if town && value.is_empty(){continue;}
        let method=format!("{key}_method");
        let mode=match (key,if here{""}else{field(f,&method)}){
            ("rating",_) if here=>"gt",
            ("rating","Less than")|("released","Before")=>"lt",
            ("rating","More than")|("released","After")=>"gt",
            ("rating"|"released",_)=>"eq",
            (_,"Begins with")=>"bw",(_,"Ends with")=>"ew",_=>"cw"
        };
        add(key,value);
        add(&method,mode);
    }
    if town{
        for (i,genre) in TOWN_GENRES.iter().enumerate(){
            let state=match field(f,&format!("genre-{}",i+1)){"Include"=>"1","Exclude"=>"2",_=>continue};
            add(&format!("genres[{genre}]"),state);
        }
    }else{
        let genres=if here{HERE_GENRES}else{FOX_GENRES};
        for (param,mode) in [("genres","Include"),("nogenres","Exclude")]{
            let ids:Vec<_>=(1..=genres.len()).filter(|i|field(f,&format!("genre-{i}"))==mode).map(|i|i.to_string()).collect();
            add(param,&ids.join(","));
        }
        url.push_str(if here{"&sort&stype=1&name"}else{"&sort=&stype=1"});
    }
    url
}
