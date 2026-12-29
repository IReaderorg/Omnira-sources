// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.hi.bollyflix";
    const NAME: &'static str = "BollyFlix";
    const LANG: &'static str = "hi";
    const PROFILE: Profile = Profile::Bolly;
    const DESCRIPTION: &'static str =
        "फ़िल्में और सीरीज़ देखें। प्लेबैक उपलब्ध वीडियो लिंक और इंस्टॉल किए गए एक्सट्रैक्टर पर निर्भर है।";
    const ORIGINS: &'static [&'static str] = &["https://new.bollyflix.ng"];
    const RESOLVERS: &'static [csx_catalog::Resolver] = &[
        csx_catalog::binding::<Self>(),
        csx_catalog::pages_binding::<Self>(),
    ];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("home", "Home", "/"),
        ("bollywood", "Bollywood Movies", "/movies/bollywood/"),
        ("hollywood", "Hollywood Movies", "/movies/hollywood/"),
        ("anime", "Anime", "/anime/"),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
