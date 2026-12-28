// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use europe_video::video;

const SITE: Resolver = Resolver {
    key: "public",
    label: "Public archive",
    origin: "https://player.example.org",
    exchange: None,
    supports: |item| {
        matches!(
            (item.work_key, item.part_key, item.episode),
            ("shows/field/", "S02E01", true) | ("field", "film", false)
        )
    },
    load: |item, links| {
        assert!(item.episode);
        assert_eq!((item.work_key, item.part_key), ("shows/field/", "S02E01"));
        links.add(video(
            "hd",
            "High",
            "https://media.example.org/show.m3u8",
            "hls",
        )?)?;
        links.add(Track::file(
            "en",
            "subtitle",
            "English",
            "https://media.example.org/sub.vtt".into(),
        ))?;
        Ok(())
    },
};

fn select(request: &Request, approved: Option<&str>, sites: &[Resolver]) -> Result<Page> {
    selected(
        request,
        request.playback_links()?.expect("server handle"),
        sites,
        approved,
        |path| match path {
            "shows/field/" | "field" => Ok(()),
            _ => Err(Fail::Permission),
        },
        false,
    )
}

#[test]
fn only_the_selected_work_and_episode_get_a_reviewable_choice() {
    let series = Edition::series();
    let mut work = series.work(
        "shows/field/",
        "Series",
        vec![
            series.part("S01E01", "First", vec![]),
            series.part("S02E01", "Second", vec![]),
        ],
    );
    choices(&mut work, &[], false).expect("catalog only");
    assert!(work.metadata.is_empty());
    assert!(work.parts.iter().all(|p| p.segments.is_empty()));
    choices(&mut work, &[SITE], false).expect("index");
    assert_eq!(work.parts[1].key, "S02E01");
    assert!(work.parts[0].segments.is_empty());
    assert_eq!(work.metadata.len(), 1);
    let site = &work.metadata["omnira.playback.provider.public"].values;
    assert_eq!(site.len(), 1);
    assert_eq!(site["origin"], SITE.origin);
    let track = &work.parts[1].segments[0].tracks[0];
    assert!(track.url.is_none() && !track.cast && !track.download);
    let key = track.deferred_key.clone().expect("deferred");
    work.parts.swap(0, 1);
    work.parts[0].title = "Renamed".into();
    work.parts[0].segments.clear();
    choices(&mut work, &[SITE], false).expect("same item");
    assert_eq!(
        work.parts[0].segments[0].tracks[0].deferred_key.as_ref(),
        Some(&key)
    );
    let request = Request {
        work_key: key,
        ..Request::default()
    };
    let reply = select(&request, Some("public"), &[SITE]).expect("reviewed");
    assert_eq!(reply.work.key, request.work_key);
    assert_eq!(reply.work.kind, "series");
    assert_eq!(reply.work.parts[0].kind, "episode");
    let tracks = &reply.work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert!(tracks[0].adaptive);
    assert_eq!(tracks[1].kind, "subtitle");
    assert!(reply.next_cursor.is_none());
}

#[test]
fn denied_or_missing_bindings_never_invoke_a_resolver_or_try_another_site() {
    let site = Resolver {
        load: |_, _| panic!("unapproved resolver"),
        ..SITE
    };
    let film = Edition::movie();
    let mut work = film.work("field", "Film", vec![film.part("film", "Film", vec![])]);
    choices(&mut work, &[site], false).expect("film");
    let key = work.parts[0].segments[0].tracks[0]
        .deferred_key
        .clone()
        .expect("handle");
    let mut request = Request {
        work_key: key.clone(),
        ..Request::default()
    };
    for approved in [None, Some("other")] {
        assert!(matches!(
            select(&request, approved, &[site]),
            Err(Fail::Permission)
        ));
    }
    for changed in [
        key.replace("field", "foreign"),
        key.replace("film", "S02E01"),
        key.replace("public", "other"),
    ] {
        request.work_key = changed;
        assert!(matches!(
            select(&request, Some("public"), &[site]),
            Err(Fail::Permission)
        ));
    }
    request.work_key = key;
    request.cursor = Some("next".into());
    assert!(matches!(
        select(&request, Some("public"), &[site]),
        Err(Fail::Permission)
    ));
    request.cursor = None;
    let empty = Resolver {
        load: |_, _| Ok(()),
        ..site
    };
    let second = Resolver {
        key: "other",
        ..site
    };
    assert!(matches!(
        select(&request, Some("public"), &[empty, second]),
        Err(Fail::Unavailable)
    ));
    let removed = Resolver {
        load: |_, _| Err(Fail::Removed),
        ..site
    };
    assert!(matches!(
        select(&request, Some("public"), &[removed, second]),
        Err(Fail::Removed)
    ));
}

#[test]
fn invalid_or_ambiguous_bindings_keep_the_film_display_only() {
    let film = Edition::movie();
    let mut work = film.work("field", "Film", vec![film.part("film", "Film", vec![])]);
    for origin in [
        "http://player.example.org",
        "https://player.example.org/other",
        "https://player.example.org?query",
        "https://127.0.0.1",
    ] {
        choices(&mut work, &[Resolver { origin, ..SITE }], false).expect("display only");
    }
    choices(&mut work, &[SITE, SITE], false).expect("ambiguous");
    choices(&mut work, &[SITE; 17], false).expect("too many providers");
    assert!(work.metadata.is_empty());
    assert!(work.parts[0].segments.is_empty());
    let other = Resolver {
        key: "second",
        ..SITE
    };
    choices(&mut work, &[SITE, other], false).expect("two explicit choices");
    let tracks = &work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert_ne!(tracks[0].deferred_key, tracks[1].deferred_key);
    assert_eq!(work.metadata.len(), 2);
}

#[test]
fn exchange_is_attached_only_to_supported_eligible_rows_and_cannot_downgrade() {
    let site = Resolver {
        exchange: Some(Exchange {
            bootstrap: "/bootstrap",
            field: "data.binding",
            submit: "/play",
        }),
        load: |_, _| panic!("a host without exchange support cannot resolve"),
        ..SITE
    };
    let film = Edition::movie();
    let mut work = film.work("field", "Film", vec![film.part("film", "Film", vec![])]);
    choices(&mut work, &[site], false).expect("legacy listing");
    assert!(work.metadata.is_empty() && work.parts[0].segments.is_empty());
    let mut unrelated = film.work("other", "Other", vec![film.part("film", "Other", vec![])]);
    choices(&mut unrelated, &[site], true).expect("unavailable");
    assert!(unrelated.metadata.is_empty() && unrelated.parts[0].segments.is_empty());
    choices(&mut work, &[site], true).expect("eligible");
    assert_eq!(work.metadata.len(), 2);
    let descriptor = &work.metadata["omnira.playback.exchange.public"];
    assert_eq!(descriptor.version, 1);
    assert_eq!(descriptor.values.len(), 3);
    assert_eq!(descriptor.values["bootstrap"], "/bootstrap");
    assert_eq!(descriptor.values["field"], "data.binding");
    assert_eq!(descriptor.values["submit"], "/play");
    let request = Request {
        work_key: work.parts[0].segments[0].tracks[0]
            .deferred_key
            .clone()
            .expect("choice"),
        ..Request::default()
    };
    assert!(matches!(
        select(&request, Some("public"), &[site]),
        Err(Fail::Permission)
    ));
}
