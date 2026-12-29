//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/fastestmanga (FastestManga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Edition1;

impl Profile for Edition1 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.fastestmanga",
        name: "Fastest Manga",
        language: "en",
        origin: "https://www.fastestmanga.com",
        base: "https://www.fastestmanga.com/en",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            // The base already contains the language folder.
            html: true,
            directory: "manga",
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.fastestmanga",
        name: "Fastest Manga",
        language: "tr",
        origin: "https://www.fastestmanga.com",
        base: "https://www.fastestmanga.com/tr",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            // The base already contains the language folder.
            html: true,
            directory: "manga",
            ..Default::default()
        }
    }
}

struct Edition3;

impl Profile for Edition3 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.fastestmanga",
        name: "Fastest Manga",
        language: "ar",
        origin: "https://www.fastestmanga.com",
        base: "https://www.fastestmanga.com/ar",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            // The base already contains the language folder.
            html: true,
            directory: "manga",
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
