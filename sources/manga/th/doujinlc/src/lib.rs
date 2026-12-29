//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/doujinlc (DoujinLc.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.doujinlc",
        name: "Doujin-Lc",
        language: "th",
        origin: "https://doujin-lc.net",
        base: "https://doujin-lc.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "doujin",
            manga_only: false,
            pages: ".reading-content img:not(a[href*=comicgo] img)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
