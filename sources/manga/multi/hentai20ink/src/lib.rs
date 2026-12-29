//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/hentai20ink (Hentai20Ink.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Edition1;

impl Profile for Edition1 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.multi.hentai20ink",
        name: "Hentai20.ink (unoriginal)",
        language: "multi",
        origin: "https://www.hentai20.ink",
        base: "https://www.hentai20.ink",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            route: "hentai20ink",
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.hentai20ink",
        name: "Hentai20.ink (unoriginal)",
        language: "en",
        origin: "https://www.hentai20.ink",
        base: "https://www.hentai20.ink",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            route: "hentai20ink",
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

struct Edition3;

impl Profile for Edition3 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ko.hentai20ink",
        name: "Hentai20.ink (unoriginal)",
        language: "ko",
        origin: "https://www.hentai20.ink",
        base: "https://www.hentai20.ink",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            route: "hentai20ink",
            mode: ChapterMode::MangaAjax,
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
