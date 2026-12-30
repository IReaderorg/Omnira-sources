use super::*;

#[test]
fn only_public_entries_of_the_declared_catalog_are_titles() {
    let key = "disk9/TV%20SERIES/Example%20Title/";
    assert_eq!(identify(key), Ok(key));
    assert_eq!(kind(key), "series");
    assert_eq!(kind("disk7/ANIME%20-%20PART%20TWO/Series/"), "anime");
    for bad in [
        "disk9/TV%20SERIES/",
        "disk9/TV%20SERIES/../",
        "unlisted/Test/",
        "disk9/TV%20SERIES/%2e%2e/",
        "disk9/TV%20SERIES/dir%2Fadmin/",
        "disk9/TV%20SERIES/title/?secret",
        "disk9/TV%20SERIES/dir/other/",
    ] {
        assert!(identify(bad).is_err());
    }
    assert!(identify("disk9/TV%20SERIES/A/Example/").is_ok());
}

#[test]
fn directory_listing_excludes_parent_private_files_and_foreign_hosts() {
    let rows = [
        "../",
        "/elsewhere.mp4",
        "https://media.test/episode.mp4",
        "A.mkv",
        "s01e01.mp4",
        "s01e02.m4v",
        "s01e02.m4v",
        "password.txt",
        ".private.mp4",
        "folder/test.mp4",
        "example.mp4?key=1",
    ];
    let files: Vec<_> = rows.into_iter().filter_map(media_file).collect();
    assert_eq!(files.len(), 3);
    let folder = ListingPage {
        dirs: vec![],
        files: files
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        captions: vec![],
    };
    let item = movie("disk1/English%20Movies/Example/", &folder).unwrap();
    assert_eq!(item.work.parts[0].segments[0].tracks.len(), 2);
    assert!(
        item.work.parts[0].segments[0]
            .tracks
            .iter()
            .all(|t| !t.download && !t.cast)
    );
    assert_eq!(display("Episode%2002"), "Episode 02");
}

#[test]
fn no_season_shift_or_loss_of_zero_padded_episode_numbers() {
    assert_eq!(numbers("Series%20S01E07.mp4"), Some((1, 7)));
    assert_eq!(numbers("Show.S03E007.mp4"), Some((3, 7)));
    assert_eq!(numbers("Show.2023.720p.mp4"), None);
    assert_eq!(numbers("S1E1-2.mp4"), None);
}

#[test]
fn explicit_filename_metadata_only() {
    assert_eq!(numbers("Show%20S03E007%20720P.mp4"), Some((3, 7)));
    assert!(media_file("Show%20Preview%20HD.mp4").is_none());
    assert_eq!(audio("Show Bangla").as_deref(), Some("bn"));
    assert!(audio("Show Bangla English").is_none());
    assert!(sidecar("Example.720p.vtt").is_none());
    assert!(sidecar("Example.exe.vtt").is_none());
    assert!(quality("720p%20extras").is_none());
}
