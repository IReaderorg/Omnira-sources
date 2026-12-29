// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.vegamovies";
    const NAME: &'static str = "VegaMovies";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Vega;
    const DESCRIPTION: &'static str =
        "फ़िल्में और सीरीज़ देखें। प्लेबैक उपलब्ध वीडियो लिंक और इंस्टॉल किए गए एक्सट्रैक्टर पर निर्भर है।";
    const ORIGINS: &'static [&'static str] =
        &["https://vegamovies.mq", "https://v3-cinemeta.strem.io"];
    const RESOLVERS: &'static [csx_catalog::Resolver] = &[
        csx_catalog::binding::<Self>(),
        csx_catalog::pages_binding::<Self>(),
    ];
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
        ("anime", "Anime Series", "/category/anime-series/page/"),
        ("korean", "Korean Series", "/category/korean-series/page/"),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
