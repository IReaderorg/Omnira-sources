// SPDX-License-Identifier: GPL-3.0-or-later
use csx_catalog::{Profile, Site};

struct Provider;

impl Site for Provider {
    const ID: &'static str = "org.omnira.en.moviesmod";
    const NAME: &'static str = "Moviesmod";
    const LANG: &'static str = "en";
    const PROFILE: Profile = Profile::Mod;
    const DESCRIPTION: &'static str = "Browse films and series. Playback depends on published video links and installed extractors.";
    const ORIGINS: &'static [&'static str] = &["https://moviesleech.rest"];
    const RESOLVERS: &'static [csx_catalog::Resolver] = &[
        csx_catalog::binding::<Self>(),
        csx_catalog::pages_binding::<Self>(),
    ];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("home", "Home", "/page/"),
        ("series", "Latest Web Series", "/web-series/on-going/page/"),
        ("movies", "Latest Movies", "/movies/page/"),
        ("anime", "Anime", "/animated-web-series/page/"),
    ];
}

type Guest = csx_catalog::Guest<Provider>;
omnira_source_sdk::export_extended_source!(Guest);
