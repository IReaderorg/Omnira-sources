//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/mangatilkisi (MangaTilkisi.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.mangatilkisi",
        name: "MangaTilkisi",
        language: "tr",
        origin: "https://www.tilkiscans.com",
        base: "https://www.tilkiscans.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            title: "#mgcr-series-title",
            status: "",
            cover: ".mgcr-modern-card__cover img",
            genres: ".mgcr-modern-card__genres a",
            chapter_link: "a:not(.chapter-thumbnail)",
            route: "mangatilkisi",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
