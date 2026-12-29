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

fn choices(
    work: &mut Work,
    sites: &[Resolver],
    exchange: bool,
    offers: Option<Offers>,
) -> Result<()> {
    super::choices(
        work,
        Routes {
            sites,
            exchange,
            stepped: &[],
            steps: false,
        },
        offers,
    )
}

fn select(request: &Request, approved: Option<&str>, sites: &[Resolver]) -> Result<Page> {
    selected(
        request,
        request.playback_links()?.expect("server handle"),
        Routes {
            sites,
            exchange: false,
            stepped: &[],
            steps: false,
        },
        approved,
        |path| match path {
            "shows/field/" | "field" => Ok(()),
            _ => Err(Fail::Permission),
        },
        |request, site, item| item.direct(request, site),
    )
}

#[test]
fn stepped_selection_is_negotiated_and_the_prefix_cannot_be_swapped() {
    let sites = [SITE];
    let routes = |steps| Routes {
        sites: &sites,
        exchange: false,
        stepped: &["public"],
        steps,
    };
    let series = Edition::series();
    let mut work = series.work(
        "shows/field/",
        "Show",
        vec![series.part("S02E01", "Episode", vec![])],
    );
    super::choices(&mut work, routes(false), None).expect("no stepped support");
    assert!(work.parts[0].segments.is_empty());
    super::choices(&mut work, routes(true), None).expect("supported");
    let key = work.parts[0].segments[0].tracks[0]
        .deferred_key
        .as_ref()
        .expect("handle");
    assert_eq!(key, "links.v1.builtin.public.steps.s.S02E01.shows.field.");
    let replay = |key: &str, supported| {
        let request = Request {
            work_key: key.into(),
            ..Request::default()
        };
        selected(
            &request,
            request.playback_links()?.expect("server handle"),
            routes(supported),
            Some("public"),
            |_| Ok(()),
            |req, site, item| item.direct(req, site),
        )
    };
    assert!(matches!(replay(key, false), Err(Fail::Permission)));
    assert!(matches!(
        replay(&key.replace(".steps.", "."), true),
        Err(Fail::Permission)
    ));
    assert!(replay(key, true).is_ok());
}

#[test]
fn published_offers_are_bound_to_parts_before_exposing_a_server() {
    let series = Edition::series();
    let mut work = series.work(
        "shows/field/",
        "Series",
        vec![
            series.part("S01E01", "First", vec![]),
            series.part("S02E01", "Second", vec![]),
        ],
    );
    let mut offers = Offers::new();
    offers
        .entry("S01E01".into())
        .or_default()
        .providers
        .insert("public");
    choices(&mut work, &[SITE], false, Some(offers)).expect("no matching part");
    assert!(work.parts.iter().all(|p| p.segments.is_empty()));
    assert!(work.metadata.is_empty());

    let mut offers = Offers::new();
    let second = offers.entry("S02E01".into()).or_default();
    second.providers.insert("public");
    second.extractors.push(Track::deferred(
        "alternate",
        "video",
        "Alternate",
        "extract/host/media.example.org/video.42".into(),
    ));
    choices(&mut work, &[SITE], false, Some(offers)).expect("selected offers");
    assert!(work.parts[0].segments.is_empty());
    let tracks = &work.parts[1].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1].key, "alternate");
    assert!(
        tracks
            .iter()
            .all(|t| !t.download && !t.cast && t.url.is_none())
    );
}

#[test]
fn distinct_index_referrals_survive_but_rebinding_is_atomic() {
    let make = |key: &str, file: &str| {
        let mut row = Track::deferred(
            key,
            "video",
            key,
            format!("extract/host/cdn.example.org/{file}"),
        );
        row.expires_at = Some(2_200_000_000);
        row
    };
    let mut rows = Vec::new();
    append_referrals(
        &mut rows,
        vec![make("a", "one"), make("b", "two"), make("a", "one")],
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].expires_at, Some(2_200_000_000));
    assert!(matches!(
        append_referrals(&mut rows, vec![make("next", "three"), make("next", "four")]),
        Err(Fail::Stale)
    ));
    assert_eq!(rows.len(), 2);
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
    choices(&mut work, &[], false, None).expect("catalog only");
    assert!(work.metadata.is_empty());
    assert!(work.parts.iter().all(|p| p.segments.is_empty()));
    choices(&mut work, &[SITE], false, None).expect("index");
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
    choices(&mut work, &[SITE], false, None).expect("same item");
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
    choices(&mut work, &[site], false, None).expect("film");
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
        choices(&mut work, &[Resolver { origin, ..SITE }], false, None).expect("display only");
    }
    choices(&mut work, &[SITE, SITE], false, None).expect("ambiguous");
    choices(&mut work, &[SITE; 17], false, None).expect("too many providers");
    assert!(work.metadata.is_empty());
    assert!(work.parts[0].segments.is_empty());
    let other = Resolver {
        key: "second",
        ..SITE
    };
    choices(&mut work, &[SITE, other], false, None).expect("two explicit choices");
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
    choices(&mut work, &[site], false, None).expect("legacy listing");
    assert!(work.metadata.is_empty() && work.parts[0].segments.is_empty());
    let mut unrelated = film.work("other", "Other", vec![film.part("film", "Other", vec![])]);
    choices(&mut unrelated, &[site], true, None).expect("unavailable");
    assert!(unrelated.metadata.is_empty() && unrelated.parts[0].segments.is_empty());
    choices(&mut work, &[site], true, None).expect("eligible");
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
