//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/manhwa18cc (Manhwa18Cc.kt) and lib-multisrc/yiimadara.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Edition1;

impl Profile for Edition1 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwa18cc",
        name: "Manhwa18.cc",
        language: "en",
        origin: "https://manhwa18.cc",
        base: "https://manhwa18.cc",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "webtoon",
            directory: "webtoons",
            raw: "raw",
            completed: true,
            search: "q",
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.ko.manhwa18cc",
        name: "Manhwa18.cc",
        language: "ko",
        origin: "https://manhwa18.cc",
        base: "https://manhwa18.cc",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "webtoon",
            directory: "webtoons",
            raw: "raw",
            completed: true,
            search: "q",
            ..Default::default()
        }
    }
}

struct Edition3;

impl Profile for Edition3 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.multi.manhwa18cc",
        name: "Manhwa18.cc",
        language: "multi",
        origin: "https://manhwa18.cc",
        base: "https://manhwa18.cc",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "webtoon",
            directory: "webtoons",
            raw: "raw",
            completed: true,
            search: "q",
            ..Default::default()
        }
    }
}

use omnira_source_sdk::templates::{Variant, Variants};

struct Package;
impl Variants for Package {
    fn variants() -> Vec<Variant> {
        vec![
            Variant::extended::<Guest<Edition1>>(),
            Variant::extended::<Guest<Edition2>>(),
            Variant::extended::<Guest<Edition3>>(),
        ]
    }
}

omnira_source_sdk::export_source!(Package, dispatch_variants);
