use super::*;

#[test]
fn lookup_keys_are_reversible_but_never_hosts_or_queries() {
    let (key, wrong) = if SERIES {
        ("s/show/watch-22", "m/film/9")
    } else {
        ("m/film/9", "s/show/watch-22")
    };
    assert!(identify(wrong).is_err());
    assert_eq!(identify(key), Ok(key));
    assert_eq!(restore(&encode(key).unwrap()).unwrap(), key);
    for bad in [
        "//private.test",
        "../outside",
        "s/work?api=1",
        "s/../x",
        "account#secret",
        "s/%2e/x",
        "s/02//child",
    ] {
        assert!(identify(bad).is_err());
    }
    assert!(restore("s..private").is_err());
}

#[test]
fn disabled_creds_and_foreign_controls_are_not_followed() {
    for raw in [
        "http://movies.discoveryftp.net/s/1",
        "https://movies.discoveryftp.net.other.test/s/1",
        "https://u@movies.discoveryftp.net/s/1",
        "//example.test/season/1",
    ] {
        assert!(local(raw).is_none());
    }
    assert!(movie_search(".").is_err());
    assert!(movie_search("../track").is_err());
    assert!(movie_search("A B").unwrap().ends_with("/m/find/A%20B"));
}

#[test]
fn an_edition_change_cannot_retarget_a_saved_choice() {
    let first = asset("https://media.example.test/show/720p.mp4?s=1").unwrap();
    let refreshed = asset("https://media.example.test/show/720p.mp4?s=2").unwrap();
    let changed = asset("https://media.example.test/show/other.mp4").unwrap();
    assert_eq!(first.0, refreshed.0);
    assert_ne!(first.0, changed.0);
    assert!(asset("https://media.example.test/hosted_player").is_none());
}
