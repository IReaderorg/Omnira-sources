// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.rogmovies";
    const NAME: &'static str = "Rogmovies";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Vega;
    const DESCRIPTION: &'static str =
        "फ़िल्मों और सीरीज़ की सूची और उपलब्ध एपिसोड की जानकारी। वीडियो प्लेबैक उपलब्ध नहीं है।";
    const ORIGINS: &'static [&'static str] =
        &["https://rogmovies.vip", "https://v3-cinemeta.strem.io"];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("home", "Home", "/page/"),
        ("netflix", "Netflix", "/category/web-series/netflix/page/"),
        (
            "hotstar",
            "Disney Plus Hotstar",
            "/category/web-series/disney-plus-hotstar/page/",
        ),
        (
            "prime",
            "Amazon Prime",
            "/category/web-series/amazon-prime-video/page/",
        ),
        (
            "mx",
            "MX Original",
            "/category/web-series/mx-original/page/",
        ),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
