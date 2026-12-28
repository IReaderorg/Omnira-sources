// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.moviesdrive";
    const NAME: &'static str = "MoviesDrive";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Drive;
    const DESCRIPTION: &'static str =
        "फ़िल्मों और सीरीज़ की सूची और उपलब्ध एपिसोड की जानकारी। वीडियो प्लेबैक उपलब्ध नहीं है।";
    const ORIGINS: &'static [&'static str] = &["https://moviesdrive.forum"];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("home", "Home", "/page/"),
        ("prime", "Prime Video", "/category/amzn-prime-video/page/"),
        ("netflix", "Netflix", "/category/netflix/page/"),
        ("hotstar", "Hotstar", "/category/hotstar/page/"),
        ("anime", "Anime", "/category/anime/page/"),
        ("k-drama", "K Drama", "/category/k-drama/page/"),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
