//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/readmanga18 (ReadManga18.kt) and lib-multisrc/yiimadara.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Provider;

impl Profile for Provider {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.readmanga18",
        name: "ReadManga18",
        language: "en",
        origin: "https://readmanga18.com",
        base: "https://readmanga18.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "manga",
            raw: "raw",
            completed: false,
            search: "s",
            slash: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
