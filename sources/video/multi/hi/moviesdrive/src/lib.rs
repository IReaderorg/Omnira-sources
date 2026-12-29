// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.moviesdrive";
    const NAME: &'static str = "MoviesDrive";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Drive;
    const DESCRIPTION: &'static str =
        "फ़िल्में और सीरीज़ देखें। प्लेबैक उपलब्ध वीडियो लिंक और इंस्टॉल किए गए एक्सट्रैक्टर पर निर्भर है।";
    const ORIGINS: &'static [&'static str] = &["https://moviesdrive.forum"];
    const RESOLVERS: &'static [csx_catalog::Resolver] = &[
        csx_catalog::binding::<Self>(),
        csx_catalog::pages_binding::<Self>(),
    ];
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
