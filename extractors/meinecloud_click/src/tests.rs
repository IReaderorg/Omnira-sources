// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use reference::Part;

#[test]
fn only_the_selected_public_item_round_trips() {
    let part = Part::Episode(2, 1);
    let url = "https://meinecloud.click/video/River_09";
    let track = part.relay(url).expect("exact link");
    let target = track.deferred_key.expect("separate extractor");
    let key = target
        .strip_prefix("extract/org.omnira.de.meinecloud/s.2.1.")
        .expect("bound episode");
    assert_eq!(key, "csx1.video.River_09");
    let (picked, page) = Part::page(&format!("s.2.1.{key}")).expect("isolated GET");
    assert_eq!(picked, part);
    assert_eq!(page, url);
    for bad in [
        "m.relay1.p.login",
        "s.02.1.csx1.video.River_09",
        "s.2.0.csx1.video.River_09",
        "s.2.1.relay1.p.River_09?session=1",
        "m.relay1.p.River_09/extra",
        "s.2.1.relay1.p.S02E03",
    ] {
        assert!(Part::page(bad).is_err(), "{bad}");
    }
    assert!(
        part.relay("https://meinecloud.click.evil.test/video/River_09")
            .is_none()
    );
}

#[test]
fn mirrors_cannot_turn_into_media_or_a_second_relay() {
    let part = Part::Episode(2, 1);
    let mut tracks = vec![];
    for (hint, url) in [
        ("S02E03", "https://vidoza.net/embed-Other003.html"),
        ("Preview", "https://vidoza.net/embed-Other004.html"),
        ("Film", "https://screen.example.org/file.mp4"),
        ("Mirror", "https://meinecloud.click/video/Other_01"),
        ("S02E01", "https://dr0pstream.com/Other_02"),
        (
            "S02E01 English 720p",
            "https://vidoza.net/embed-River009.html",
        ),
        ("Duplicate", "https://vidoza.net/embed-River009.html"),
        ("S02E01", "https://vidoza.net/embed-River010.html"),
    ] {
        part.offer_player(&mut tracks, hint, url);
    }
    assert_eq!(tracks.len(), 2);
    assert!(
        tracks
            .iter()
            .all(|t| t.url.is_none() && !t.cast && !t.download)
    );
    assert_eq!(tracks[0].label, "Vidoza 720p");
    assert_eq!(tracks[0].language.as_deref(), Some("en"));
    assert_ne!(tracks[0].key, tracks[1].key);
    assert_ne!(tracks[0].deferred_key, tracks[1].deferred_key);
}
