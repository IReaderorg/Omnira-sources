use super::*;
use serde_json::json;

const SERIES: &str = "11111111-1111-4111-8111-111111111111";
const ISSUE: &str = "22222222-2222-4222-8222-222222222222";
const STORY: &str = "33333333-3333-4333-8333-333333333333";

fn sample() -> serde_json::Value {
    json!({"@type":"ComicSeries","name":"Tide","identifier":SERIES,"url":format!("{FEED}{SERIES}"),
        "contentRating":"COMICSERIES_TEENS","copyrightNotice":"Studio A",
        "issues":[{"identifier":ISSUE,"name":"Two","stories":[
            {"identifier":STORY,"storyImage":{"base_url":format!("{PAGES}/{SERIES}/{ISSUE}/{STORY}/"),"story":"story.webp"}}
        ]},{"identifier":STORY,"name":"Locked","stories":[]}]})
}

fn parse(data: serde_json::Value) -> Result<Series, String> {
    let mut feed: Series = serde_json::from_value(data).expect("synthetic SSS");
    feed.validate(SERIES)?;
    Ok(feed)
}

#[test]
fn only_syndicated_issues_and_original_pages() {
    let feed = parse(sample()).expect("public");
    assert_eq!(feed.issues.len(), 1);
    assert!(feed.issue(STORY).is_err());
    let pages = feed.issue(ISSUE).expect("issue").pages().expect("pages");
    assert_eq!(
        pages,
        [format!("{PAGES}/{SERIES}/{ISSUE}/{STORY}/story.webp")]
    );
    for url in [
        "https://ay1.taddy.org.invalid/",
        "https://ay1.taddy.org/../",
        "https://ay1.taddy.org@invalid.example/",
    ] {
        let mut v = sample();
        v["issues"][0]["stories"][0]["storyImage"]["base_url"] = json!(url);
        assert!(parse(v).and_then(|s| s.issue(ISSUE)?.pages()).is_err());
    }
}

#[test]
fn no_implicit_access_on_changed_metadata() {
    for rating in ["COMICSERIES_ADULTS", "COMICSERIES_EROTICA", ""] {
        let mut v = sample();
        v["contentRating"] = json!(rating);
        assert!(parse(v).is_err());
    }
    let mut v = sample();
    v["url"] = json!(format!("{FEED}{STORY}"));
    assert!(parse(v).is_err());
    let mut v = sample();
    v["issues"][0]["stories"][0]["storyImage"]["story"] = json!("story.webp?redirect=x");
    assert!(parse(v).and_then(|s| s.issue(ISSUE)?.pages()).is_err());
}

#[test]
fn search_and_filters_use_separate_escaped_values() {
    let fields = [
        FilterValue {
            id: "genre".into(),
            value: "Action".into(),
        },
        FilterValue {
            id: "creator".into(),
            value: "Jo & Co".into(),
        },
    ];
    let url = directory_url("hi there", 2, &fields).expect("search");
    assert!(url.contains("?q=hi%20there&"));
    assert!(url.ends_with("page=2&limit=25&genre=COMICSERIES_ACTION&creator=Jo%20%26%20Co"));
    assert!(directory_url("", 0, &[]).is_err());
    assert!(directory_url("", 1, &[fields[1].clone(), fields[1].clone()]).is_err());
}
