//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/mangadna (MangaDNA.kt) and lib-multisrc/yiimadara.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Edition1;

impl Profile for Edition1 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangadna",
        name: "MangaDNA",
        language: "en",
        origin: "https://mangadna.com",
        base: "https://mangadna.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "manga",
            raw: "manhwa-raw",
            completed: false,
            search: "q",
            dna: true,
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.multi.mangadna",
        name: "MangaDNA",
        language: "multi",
        origin: "https://mangadna.com",
        base: "https://mangadna.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "manga",
            raw: "manhwa-raw",
            completed: false,
            search: "q",
            dna: true,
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
        ]
    }
}

omnira_source_sdk::export_source!(Package, dispatch_variants);
