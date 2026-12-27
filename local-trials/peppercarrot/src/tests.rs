use super::*;
const INDEX: &str = include_str!("../fixtures/index.json");

fn filter(id: &str,value: &str)->FilterValue{
    FilterValue{id:id.into(),value:value.into()}
}

#[test]
fn language_filter_is_applied_before_paging_and_sorting(){
    let list = parse(INDEX).expect("synthetic index");
    let first = catalog(&list, "", 1, &[], false).expect("oldest");
    assert_eq!(first.books.len(),PAGE_SIZE);
    assert!(first.has_next_page);
    assert!(first.books[0].key.ends_with("/kr/webcomic/ep01_Clouds.html"));
    let end = catalog(&list,"",2,&[],false).expect("next");
    assert_eq!(end.books.len(),1);
    assert!(end.books[0].key.ends_with("/ep14_Moon-Light.html"));
    assert!(!end.has_next_page);
    let latest = catalog(&list,"",1,&[],true).expect("newest");
    assert_eq!(latest.books[0].key,end.books[0].key);
    for query in ["moon light","14화","ep14","Moon-Light"] {
        assert_eq!(catalog(&list,query,1,&[],false).expect("search").books, end.books);
    }
    let en = catalog(&list,"",1,&[filter("language","en"),filter("length","short")],false).expect("English");
    assert_eq!(en.books.len(),1);
    assert!(en.books[0].key.ends_with("/en/webcomic/ep02_Sun.html"));
    assert!(catalog(&list,"",0,&[],false).is_err());
    assert!(catalog(&list,"",1,&[filter("language","other")],false).is_err());
}

#[test]
fn delivery_and_credits_are_bound_to_an_indexed_translation(){
    let list = parse(INDEX).expect("index");
    let entry = selected(&list,"kr/webcomic/ep01_Clouds.html").expect("approved");
    let part = entry.part(true);
    assert_eq!(part.direction.as_deref(),Some("vertical"));
    assert_eq!(part.language.as_deref(),Some("ko"));
    assert_eq!(part.segments.len(),5);
    for (n, s) in part.segments.iter().enumerate() {
        let img=&s.tracks[0];
        assert!(img.download);
        assert_eq!(img.url,Some(format!("{BASE}/0_sources/ep01_Clouds/low-res/kr_Pepper-and-Carrot_by-David-Revoy_E01P{n:02}.jpg")));
    }
    let credit=entry.credit();
    for expected in [LICENSE,AUTHOR,"ep01_Clouds","CC BY 4.0"]{assert!(credit.contains(expected));}
    assert!(entry.part(false).segments.is_empty());
    for bad in ["kr/webcomic/ep02_Sun.html","kr/webcomic/ep01_Other.html","xx/webcomic/ep01_Clouds.html","en/webcomic/ep01_Clouds.html?key=other","kr/webcomic/../ep01_Clouds.html"]{
        assert!(selected(&list,bad).is_err());
    }
}

#[test]
fn invalid_index_and_request_inputs_fail_closed(){
    for bad in ["[]".into(), INDEX.replace("ep01_Clouds","ep00_Bad"),INDEX.replace("ep02_Sun","ep01_Clouds"), INDEX.replace("Moon-Light","Moon/Other"), INDEX.replace("\"total_pages\":4","\"total_pages\":9999")]{
        assert!(parse(&bad).is_err());
    }
    let req=Request{work_key:"kr/webcomic/ep01_Clouds.html".into(),..Request::default()};
    let page=Comics.content(&req).expect("offline");
    assert_eq!(page.work.kind,"comic");
    assert_eq!(page.work.language.as_deref(),Some("ko"));
    assert!(Comics.resolve(&Request{part_key:Some("foreign".into()),..req}).is_err());
    assert!(Comics.get_book_details("https://other.invalid/kr/webcomic/ep01_Clouds.html").is_err());
}
