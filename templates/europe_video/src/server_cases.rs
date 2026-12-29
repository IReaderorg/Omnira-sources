// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::video;

const ARCHIVE: Server = Server {
    key: "archive",
    label: "Archive",
    origin: "https://archive.example",
    supports: |id, series| series && id == "item.3",
    load: |_, _, _| Err(Fail::Region),
};
const PUBLIC: Server = Server {
    key: "public",
    label: "Public",
    origin: "https://player.example",
    supports: |id, series| series && id == "item.3",
    load: |id, series, links| {
        assert_eq!(id, "item.3");
        assert!(series);
        links.add(video(
            "adaptive",
            "Master",
            "https://media.example/series.m3u8",
            "hls",
        )?)?;
        links.add(video(
            "source",
            "Original",
            "https://media.example/full.mp4",
            "mp4",
        )?)?;
        links.add(Track::file(
            "caption",
            "subtitle",
            "Deutsch",
            "https://media.example/full.vtt".into(),
        ))?;
        Ok(())
    },
};

#[test]
fn routing_keeps_stable_keys_and_independently_approved_origins() {
    let registry = Registry::new(ARCHIVE, &[PUBLIC]).unwrap();
    let mut work = Edition::series().work("series", "Show", vec![]);
    assert!(
        registry
            .offers(&mut work, "item.4", true)
            .unwrap()
            .is_empty()
    );
    assert!(work.metadata.is_empty());
    let offers = registry.offers(&mut work, "item.3", true).unwrap();
    assert_eq!(offers.len(), 2);
    assert_eq!(
        work.metadata["omnira.playback.provider.public"].values["origin"],
        PUBLIC.origin
    );
    let request = |i: usize| Request {
        work_key: offers[i].deferred_key.clone().unwrap(),
        ..Request::default()
    };
    assert!(matches!(
        registry.resolve(&request(0), Some("archive"), direct),
        Err(Fail::Region)
    ));
    assert!(matches!(
        registry.resolve(&request(1), Some("archive"), direct),
        Err(Fail::Permission)
    ));
    let page = registry
        .resolve(&request(1), Some("public"), direct)
        .unwrap();
    let tracks = &page.work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 3);
    assert!(tracks[0].adaptive);
    assert_eq!(tracks[1].format.as_deref(), Some("mp4"));
    assert_eq!(tracks[2].kind, "subtitle");
    assert!(tracks.iter().all(|track| !track.download && !track.cast));
}

#[test]
fn unsupported_identity_or_media_kind_never_reaches_selected_callback() {
    assert!(Registry::new(PUBLIC, &[PUBLIC]).is_err());
    let registry = Registry::new(PUBLIC, &[]).unwrap();
    for key in [
        "links.v1.builtin.public.s.item.4",
        "links.v1.builtin.public.m.item.3",
        "links.v1.builtin.public.s.item..3",
        "links.v1.svc.public.s.item.3",
    ] {
        let request = Request {
            work_key: key.into(),
            ..Request::default()
        };
        assert!(
            registry
                .resolve(&request, Some("public"), |_, _, _, _| {
                    panic!("invalid selection reached provider")
                })
                .is_err()
        );
    }
}
