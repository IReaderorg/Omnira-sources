//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/yonabar (YonaBar.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.yonabar",
        name: "Yona Bar",
        language: "ar",
        origin: "https://yonaber.com",
        base: "https://yonaber.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "yaoi",
            chapter_date: ".chapter-release-date .timediff",
            pages: ".reading-content img:not(#image-0\\.0)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
