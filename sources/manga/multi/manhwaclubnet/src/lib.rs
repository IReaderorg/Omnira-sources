//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/manhwaclubnet (ManhwaClubNet.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Edition1;

impl Profile for Edition1 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwaclubnet",
        name: "ManhwaClub.net",
        language: "en",
        origin: "https://manhwaclub.net",
        base: "https://manhwaclub.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "manhwaclubnet",
            mode: ChapterMode::MangaAjaxPaginated,
            ..Default::default()
        }
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ko.manhwaclubnet",
        name: "ManhwaClub.net",
        language: "ko",
        origin: "https://manhwaclub.net",
        base: "https://manhwaclub.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "manhwaclubnet",
            mode: ChapterMode::MangaAjaxPaginated,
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
