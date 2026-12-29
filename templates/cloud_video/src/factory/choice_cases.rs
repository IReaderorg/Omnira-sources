// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use omnira_source_sdk::templates::media::subtitle;

fn request() -> Request {
    Request {
        work_key: "links.v1.builtin.mirror.anime.kitsu.21.3".into(),
        ..Request::default()
    }
}

fn choices(request: &Request) -> Choices<'_> {
    Choices {
        request,
        kind: Kind::Anime,
        groups: vec![],
        count: 0,
        deferred: 0,
    }
}

fn direct(key: &str) -> Track {
    let mut track = Track::file(
        key,
        "video",
        "720p",
        format!("https://media.example/{key}.mp4"),
    );
    track.height = Some(720);
    track.expires_at = Some(2_400_000_000);
    track
}

fn mixed(request: &Request) -> Choices<'_> {
    let mut options = choices(request);
    let mut primary = Links::default();
    primary.add(direct("primary")).unwrap();
    primary
        .add(subtitle(
            "en",
            "en",
            "vtt",
            "https://media.example/en.vtt".into(),
        ))
        .unwrap();
    assert_eq!(options.links("sub", primary), Ok(2));
    for (key, file) in [("east", "e3"), ("west", "w3")] {
        let target = Extractor::Host("player.example");
        let expiry = Some(2_400_000_000);
        assert_eq!(
            options.extractor("sub", target, key, key, file, expiry),
            Ok(true)
        );
        assert_eq!(
            options.extractor("sub", target, key, key, file, expiry),
            Ok(false)
        );
    }
    options
}

#[test]
fn independent_quality_codes_can_share_an_endpoint_with_two_referrals() {
    let request = request();
    let mut options = mixed(&request);
    for codec in ["h264", "h265"] {
        let mut track = direct("same");
        track.codec = Some(codec.into());
        track.url = Some(format!("https://cdn.example/movie.mp4?choice={codec}"));
        options
            .direct_variant("sub", track, "film", Some("hd"))
            .unwrap();
    }
    assert!(
        options
            .direct_variant("sub", direct("x"), "https://cdn.example/x", None)
            .is_err()
    );
    let page = options.assemble("Episode", |_| true).unwrap();
    let rows = &page.work.parts[0].segments[0].tracks;
    assert_eq!(rows.len(), 6);
    assert_ne!(rows[4].key, rows[5].key);
    assert!(rows.iter().all(|row| !row.key.contains('?')));
}

#[test]
fn exact_referrals_retain_language_and_cut_and_obey_the_common_deadline() {
    let request = request();
    let mut options = mixed(&request);
    let target = Extractor::Host("player.example");
    let mut track = Track::deferred("north", "video", "North", target.reference("n3").unwrap());
    track.edition = Some("sub".into());
    track.language = Some("de".into());
    track.expires_at = Some(1_900_000_000);
    assert!(options.referral("dub", target, "n3", &track).is_err());
    assert!(options.referral("sub", target, "other", &track).is_err());
    assert_eq!(options.referral("sub", target, "n3", &track), Ok(true));
    assert_eq!(options.referral("sub", target, "n3", &track), Ok(false));
    options.limit(Some(2_000_000_000)).unwrap();
    let page = options.assemble("Episode", |_| true).unwrap();
    let rows = &page.work.parts[0].segments[0].tracks;
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].expires_at, Some(2_000_000_000));
    assert_eq!(rows[1].expires_at, Some(2_000_000_000));
    assert_eq!(rows[2].expires_at, Some(2_000_000_000));
    assert_eq!(rows[4].expires_at, Some(1_900_000_000));
    assert_eq!(rows[4].language.as_deref(), Some("de"));
    assert_eq!(rows[4].edition.as_deref(), Some("sub"));
}

#[test]
fn mixed_choices_preserve_direct_and_distinct_mirrors() {
    let request = request();
    for missing in [EXTRACTOR_ROUTING, EXTRACTOR_CHOICES] {
        let result = mixed(&request).assemble("Episode", |feature| feature != missing);
        assert!(matches!(result, Err(Failure::Unsupported)));
    }
    let page = mixed(&request)
        .assemble("Episode", |f| f != PLAYBACK_EDITIONS)
        .unwrap();
    assert_eq!(page.work.key, request.work_key);
    assert!(page.next_cursor.is_none());
    let [part] = page.work.parts.as_slice() else {
        panic!("one episode expected")
    };
    let [segment] = part.segments.as_slice() else {
        panic!("one cut expected")
    };
    let tracks = &segment.tracks;
    assert_eq!(tracks.len(), 4);
    assert_eq!(tracks[0].expires_at, Some(2_400_000_000));
    assert_eq!(tracks[1].language.as_deref(), Some("en"));
    assert_eq!(
        tracks[2].deferred_key.as_deref(),
        Some("extract/host/player.example/e3")
    );
    assert_eq!(
        tracks[3].deferred_key.as_deref(),
        Some("extract/host/player.example/w3")
    );
    assert_eq!(tracks[3].expires_at, tracks[0].expires_at);
    assert!(tracks.iter().all(|t| !t.cast && !t.download));
}

#[test]
fn editions_are_negotiated_and_captions_stay_in_their_group() {
    let request = request();
    let mut options = mixed(&request);
    options.direct("dub", direct("second")).unwrap();
    assert!(matches!(
        options.assemble("Episode", |f| f != PLAYBACK_EDITIONS),
        Err(Failure::Unsupported)
    ));
    let mut options = mixed(&request);
    options.direct("dub", direct("second")).unwrap();
    options.direct("alt", direct("third")).unwrap();
    assert!(options.direct("extra", direct("fourth")).is_err());
    let page = options.assemble("Episode", |_| true).unwrap();
    let groups = &page.work.parts[0].segments;
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].tracks[1].kind, "subtitle");
    assert_eq!(groups[1].tracks.len(), 1);
    assert_eq!(groups[2].key, "alt");
}

#[test]
fn direct_only_and_single_handoff_keep_older_contracts() {
    let request = request();
    let mut options = choices(&request);
    options.direct("only", direct("main")).unwrap();
    assert!(options.assemble("Episode", |_| false).is_ok());
    let mut options = choices(&request);
    options
        .extractor(
            "sub",
            Extractor::Installed("org.example.player"),
            "east",
            "East",
            "e3",
            Some(7),
        )
        .unwrap();
    let page = options
        .assemble("Episode", |f| f == EXTRACTOR_ROUTING)
        .unwrap();
    let group = &page.work.parts[0].segments[0];
    assert_eq!(group.key, "handoff");
    assert_eq!(group.tracks[0].expires_at, Some(7));
    assert_eq!(
        group.tracks[0].deferred_key.as_deref(),
        Some("extract/org.example.player/e3")
    );
}

#[test]
fn collisions_rights_and_overflow_cannot_replace_earlier_results() {
    let request = request();
    let mut options = choices(&request);
    let mut invalid = direct("forbidden");
    invalid.download = true;
    assert!(options.direct("main", invalid).is_err());
    let target = Extractor::Host("embed.example");
    for n in 0..16 {
        let key = format!("f{n}");
        options
            .extractor("main", target, &key, &key, &key, None)
            .unwrap();
    }
    assert!(
        options
            .extractor("main", target, "f0", "f0", "other", None)
            .is_err()
    );
    assert!(
        options
            .extractor("main", target, "more", "More", "more", None)
            .is_err()
    );
    for n in 0..48 {
        options
            .direct("main", direct(&format!("quality{n}")))
            .unwrap();
    }
    assert!(options.direct("main", direct("overflow")).is_err());
    let page = options.assemble("Episode", |_| true).unwrap();
    assert_eq!(page.work.parts[0].segments[0].tracks.len(), 64);
}

#[test]
fn invalid_collector_is_atomic() {
    let request = request();
    let mut options = mixed(&request);
    let mut links = Links::default();
    links.add(direct("another")).unwrap();
    let mut invalid = direct("bad");
    invalid.cast = true;
    links.add(invalid).unwrap();
    assert!(options.links("sub", links).is_err());
    assert_eq!(options.count, 4);
}

#[test]
fn local_keys_can_repeat_across_independent_edition_collectors() {
    let request = request();
    let mut options = choices(&request);
    for group in ["sub", "dub"] {
        let mut links = Links::default();
        links.add(direct("primary")).unwrap();
        links
            .add(subtitle(
                "en",
                "en",
                "vtt",
                format!("https://media.example/{group}.vtt"),
            ))
            .unwrap();
        assert_eq!(options.edition_links(group, links), Ok(2));
    }
    let page = options
        .assemble("Episode", |f| f == PLAYBACK_EDITIONS)
        .unwrap();
    let segments = &page.work.parts[0].segments;
    assert_eq!(segments[0].tracks[0].key, "sub.primary");
    assert_eq!(segments[1].tracks[1].key, "dub.en");
}
