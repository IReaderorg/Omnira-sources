use super::*;

const ID: &str = "11111111-1111-4111-8111-111111111111";

#[test]
fn language_survives_reopening_a_book() {
    let key = format!("https://mangadex.org/title/{ID}?lang=es");
    assert_eq!(book_parts(&key), Ok((ID, "es")));
    assert_eq!(book_parts(&format!("{SITE}/title/{ID}/es")), Ok((ID, "es")));
    for suffix in ["", "/", "/en/es", "/en?lang=es", "?lang=", "/xx"] {
        assert!(book_parts(&format!("{SITE}/title/{ID}{suffix}")).is_err());
    }
    assert!(book_parts(&format!("{key}&lang=en")).is_err());
    assert!(book_parts(&key.replace("mangadex.org", "invalid.example")).is_err());
}

#[test]
fn chapter_choices_keep_credits_and_reject_another_book() {
    let mut chapter = serde_json::json!({
        "type":"chapter", "id":"22222222-2222-4222-8222-222222222222",
        "attributes":{"translatedLanguage":"es","volume":"1","chapter":"2.5","title":"Faro","pages":2,"externalUrl":null},
        "relationships":[{"type":"manga","id":ID},{"type":"scanlation_group","attributes":{"name":"Luz"}}],
    });
    let item = chapters::chapter(&chapter, ID, "es")
        .expect("chapter")
        .expect("readable");
    assert_eq!(item.title, "Vol. 1 · Ch. 2.5 · Faro · Luz");
    assert_eq!(item.number, Some(2.5));
    assert!(chapters::chapter(&chapter, ID, "en").is_err());
    assert!(chapters::chapter(&chapter, "other", "es").is_err());
    chapter["attributes"]["externalUrl"] = serde_json::json!("https://other.invalid/2");
    assert!(
        chapters::chapter(&chapter, ID, "es")
            .expect("external")
            .is_none()
    );
}

#[test]
fn image_errors_do_not_return_a_partial_chapter() {
    let mut reply = serde_json::json!({"baseUrl":UPLOADS, "chapter":{
        "hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","data":["001-a.jpg","002-b.png"]}});
    let complete = chapters::images(&reply).expect("complete");
    assert_eq!(complete.len(), 2);
    for value in [
        "../page.jpg",
        "x%2F2.png",
        "/other.jpg",
        "bad.png?token=1",
        "",
    ] {
        reply["chapter"]["data"][1] = serde_json::json!(value);
        assert!(chapters::images(&reply).is_err());
    }
    reply["baseUrl"] = serde_json::json!("https://uploads.mangadex.org.invalid");
    assert_eq!(chapters::images(&reply), Err(DENIED.into()));
}

#[test]
fn paging_never_reuses_the_wrong_batch() {
    assert_eq!(offset(2, 100), Ok(100));
    assert!(offset(0, 100).is_err());
    assert!(offset(u32::MAX, 20).is_err());
    let value = serde_json::json!({"data":[1,2],"limit":2,"offset":2,"total":5});
    assert!(collection(&value, 0, 2).is_err());
    assert!(collection(&value, 2, 2).expect("second").1);
}

#[test]
fn safe_title_uses_localized_metadata_and_fixed_cover_origin() {
    let mut row = serde_json::json!({
        "id":ID,"type":"manga",
        "attributes":{"contentRating":"safe","title":{"en":"Kite"},"altTitles":[{"es":"Cometa"}],
            "tags":[{"attributes":{"name":{"en":"Mystery","es":"Misterio"}}}]},
        "relationships":[{"type":"author","attributes":{"name":"A"}},
            {"type":"cover_art","attributes":{"fileName":"cover.jpg"}}]});
    let info = catalog::details(&row, "es").expect("safe");
    assert_eq!(info.key, format!("{SITE}/title/{ID}?lang=es"));
    assert_eq!(info.title, "Cometa");
    assert_eq!(info.genres, ["Misterio"]);
    assert_eq!(info.author.as_deref(), Some("A"));
    assert_eq!(
        info.cover_url,
        Some(format!("{UPLOADS}/covers/{ID}/cover.jpg.256.jpg"))
    );
    row["attributes"]["contentRating"] = serde_json::json!("unknown");
    assert_eq!(catalog::details(&row, "es"), Err(DENIED.into()));
}

#[test]
fn verification_requires_an_exact_site_and_challenge_path() {
    assert!(verification_page(
        "https://mangadex.org/challenge/step?example=1#help"
    ));
    for url in [
        "https://mangadex.org/help?next=/challenge/",
        "https://mangadex.org/help#/challenge",
        "https://mangadex.org/challenge/../help",
        "https://mangadex.org/challenge-info",
        "https://mangadex.org@invalid.example/challenge",
        "https://mangadex.org.example.invalid/challenge",
        "https://mangadex.org:1234/challenge",
        "http://mangadex.org/challenge",
        "https://mangadex.org/help\\example/challenge",
    ] {
        assert!(!verification_page(url));
    }
}
