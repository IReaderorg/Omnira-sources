use super::*;

#[test]
fn responsive_pages_keep_fractional_density_and_first_equal_candidate() {
    assert_eq!(html::srcset("/sharp 2.5x, /small 2x"), Some("/sharp"));
    assert_eq!(html::srcset("/first 640w, /copy 640w"), Some("/first"));
    assert_eq!(html::srcset("/one 1x, /bad 1e9x"), Some("/one"));
    assert_eq!(html::srcset("/only"), Some("/only"));
    assert_eq!(html::srcset(" , "), None);
}

#[test]
fn foreign_and_ambiguous_paths_are_not_book_keys() {
    let origin = "https://fixture.example";
    for path in [
        "/a/../b",
        "//other.example/title",
        "/%2e%2e/title",
        "/book?url=x",
        "/a%2fb",
        "/a#x",
    ] {
        assert!(path_key(origin, &format!("{origin}{path}")).is_err());
    }
    assert!(path_key(origin, "https://fixture.example.org/manga/a").is_err());
    assert_eq!(
        path_key(origin, "https://fixture.example/manga/a/").as_deref(),
        Ok("manga/a")
    );
}

#[test]
fn a_challenge_is_never_the_last_page() {
    let response = HostHttpResponse {
        body: String::new(),
        final_url: "https://fixture.example/".into(),
        status: 200,
        headers: [("Cf-Mitigated".into(), "challenge".into())].into(),
    };
    assert_eq!(status(&response), Err("source.verification".into()));
}

#[test]
fn search_encodes_alternatives_separately() {
    let f = [FilterValue {
        id: "author".into(),
        value: "A & B".into(),
    }];
    let body = catalog::ajax(&Madara::default(), 2, "", "Snow", &f, true).expect("search");
    assert!(body.contains("page=1&"));
    assert!(body.contains("A%20%26%20B"));
    assert!(body.contains("_wp_manga_alternative"));
    assert!(!body.contains("vars%5Bs%5D="));
}

#[test]
fn reviewed_external_cover_is_only_a_candidate_for_host_grant_checks() {
    let site = "https://works.test";
    let cdn = "https://art.test/cover.jpg";
    // Negotiation lets this guest offer an external cover candidate. It does
    // not approve that origin; the host still applies this source's grants.
    for negotiated in [false, true] {
        let cover = |url: &str| routes::public_cover(site, url.into(), negotiated);
        assert_eq!(
            cover(&format!("{cdn}?v=123")).as_deref(),
            negotiated.then_some(cdn)
        );
        assert_eq!(
            cover("https://works.test/a?123").as_deref(),
            Some("https://works.test/a")
        );
        for bad in [
            "http://art.test/a",
            "https://user@art.test/a",
            "https://works.test/a?v=",
            "https://works.test/a?token=fixture",
            "https://works.test/a?v=1&key=fixture",
        ] {
            assert!(cover(bad).is_none());
        }
    }
}
