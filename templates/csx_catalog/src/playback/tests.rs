// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use video_listings::Episode;

#[test]
fn no_film_or_episode_guessing_when_headings_are_ambiguous() {
    let row = |s: u32, e: u32| Episode {
        id: format!("S{s:02}E{e:02}"),
        name: "Repeated".into(),
        season: Some(s),
        number: Some(e),
    };
    let series = Entries::Series(vec![row(1, 1), row(2, 1), row(2, 2)]);
    let selected = part_key(&series, "S02E01 720p").unwrap();
    assert_eq!(selected.as_deref(), Some("S02E01"));
    for label in ["Episode 2", "E01", "S02E01-03", "Season 2", "720p", "E10"] {
        assert!(part_key(&series, label).unwrap().is_none());
    }
    let film = Entries::Film("film".into());
    assert!(part_key(&film, "Episode 2").unwrap().is_none());
    assert_eq!(part_key(&film, "1080p").unwrap().as_deref(), Some("film"));
}

#[test]
fn public_urls_carry_quality_and_captions_but_no_offline_rights() {
    let base = "https://media.example.org";
    for href in [
        "//other.example.org/link",
        "/locked/video.mp4",
        "http://media.example.org/a",
        "/../x",
        "/trailer.mp4",
    ] {
        assert!(target(base, href).is_none());
    }
    let m = target(base, "/watch/public.m3u8").unwrap();
    let video = rendition(&m, "Full HD 1080p", Some("ja"), "One").unwrap();
    assert_eq!(video.height, Some(1080));
    assert!(video.adaptive && video.seekable);
    assert!(!video.cast && !video.download);
    assert_eq!(video.language.as_deref(), Some("ja"));
    let captions = rendition(
        "https://media.example.org/captions.vtt",
        "",
        Some("en"),
        "One",
    )
    .unwrap();
    assert_eq!(captions.kind, "subtitle");
    assert_eq!(captions.language.as_deref(), Some("en"));
    assert!(rendition("https://media.example.org/redirect", "720p", None, "One").is_none());
}

#[test]
fn the_same_endpoint_requires_published_evidence_to_split_choices() {
    let make = |q: u8, role: &str, lang: &str| {
        rendition(
            &format!("https://cdn.example.org/movie.mp4?v={q}"),
            role,
            Some(lang),
            "Site",
        )
        .unwrap()
    };
    let hd = make(1, "HD 720p x264", "fr");
    let refreshed = make(2, "HD 720p h264", "fr");
    assert_eq!(hd.key, refreshed.key);
    let mut rows = Targets::default();
    for track in [
        hd,
        refreshed,
        make(3, "HD 720p x265", "fr"),
        make(4, "HD 720p x264", "de"),
        make(5, "Full HD 1080p x264", "fr"),
    ] {
        assert!(!track.key.contains('?'));
        rows.append(track, false, None);
    }
    assert_eq!(rows.media.len(), 4);
}

#[test]
fn installed_players_survive_the_selected_refresh_without_crossing_editions() {
    use omnira_cloud_video::factory::Extractor;
    let link = "https://sendvid.com/embed/Field009";
    assert!(routes::player(link, false).is_none());
    let player = routes::player(link, true).unwrap();
    assert!(player.url.is_none() && !player.download && !player.cast);
    assert!(matches!(
        refresh::reference(player.deferred_key.as_deref().unwrap()),
        Ok((Extractor::Installed("org.omnira.es.sendvid"), "e.Field009"))
    ));
    assert!(matches!(
        refresh::reference("extract/host/vcloud.fit/csx1.file.Field009"),
        Ok((Extractor::Host("vcloud.fit"), "csx1.file.Field009"))
    ));
    for invalid in [
        "extract/host/field",
        "extract/id/a/b",
        "links.v1.svc.1.other",
    ] {
        assert!(refresh::reference(invalid).is_err());
    }
    for url in [
        "https://sendvid.com/embed/Field009?token=private",
        "https://csst.online/embed/Field009",
        "https://sendvid.com.invalid/embed/Field009",
    ] {
        assert!(routes::player(url, true).is_none());
    }
}

#[test]
fn handoffs_are_profile_bound_and_leave_authority_with_the_installed_extractor() {
    for (profile, hostname) in [
        (Profile::Drive, "hubcloud.example"),
        (Profile::Bolly, "fastdlserver.example"),
        (Profile::Drive, "new1.gdflix.example"),
        (Profile::Mod, "driveleech.example"),
        (Profile::Mod, "driveseed.example"),
        (Profile::Vega, "vcloud.example"),
    ] {
        let url = format!("https://{hostname}/file/A12");
        let track = routes::extractor(profile, &url).unwrap();
        assert_eq!(
            track.deferred_key.unwrap(),
            format!("extract/host/{hostname}/csx1.file.A12")
        );
        assert!(track.url.is_none() && !track.download && !track.cast);
        assert!(routes::extractor(profile, &format!("{url}?private=1")).is_none());
    }
    for site in [
        "https://hubcloud.example/file/abc",
        "https://gdflix.example.invalid/file/abc",
        "https://gdflix.example/drive/x/y",
        "https://gdflix.example/go/?id=1",
    ] {
        assert!(routes::extractor(Profile::Bolly, site).is_none());
    }
    let file = routes::extractor(Profile::Vega, "https://www.mediafire.com/file/River09").unwrap();
    assert_eq!(
        file.deferred_key.as_deref(),
        Some("extract/host/www.mediafire.com/mf1.River09")
    );
}
