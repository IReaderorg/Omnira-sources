// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.bollyflix";
    const NAME: &'static str = "BollyFlix";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Bolly;
    const DESCRIPTION: &'static str =
        "फ़िल्मों और सीरीज़ की सूची और उपलब्ध एपिसोड की जानकारी। वीडियो प्लेबैक उपलब्ध नहीं है।";
    const ORIGINS: &'static [&'static str] = &["https://bollyflix.frl"];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("home", "Home", "/"),
        ("bollywood", "Bollywood Movies", "/movies/bollywood/"),
        ("hollywood", "Hollywood Movies", "/movies/hollywood/"),
        ("anime", "Anime", "/anime/"),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
