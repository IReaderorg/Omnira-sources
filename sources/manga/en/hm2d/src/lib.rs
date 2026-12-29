//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/hm2d (HM2D.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.hm2d",
        name: "HM2D",
        language: "en",
        origin: "https://doujindistrict.com",
        base: "https://doujindistrict.com",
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
