//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/manga18fx (Manga18fx.kt) and lib-multisrc/yiimadara.
//! Upstream Mihon IDs (attribution only): 3157287889751723714.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Edition1;

impl Profile for Edition1 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.multi.manga18fx",
        name: "Manga18fx",
        language: "multi",
        origin: "https://manga18fx.com",
        base: "https://manga18fx.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "",
            raw: "manhwa-raw",
            completed: false,
            search: "q",
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.manga18fx",
        name: "Manga18fx",
        language: "en",
        origin: "https://manga18fx.com",
        base: "https://manga18fx.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "",
            raw: "manhwa-raw",
            completed: false,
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
        ]
    }
}

omnira_source_sdk::export_source!(Package, dispatch_variants);
