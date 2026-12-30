//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/houseofotakus (HouseOfOtakus.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.houseofotakus",
        name: "House Of Otakus",
        language: "es",
        origin: "https://houseofotakusv2.xyz",
        base: "https://houseofotakusv2.xyz",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
