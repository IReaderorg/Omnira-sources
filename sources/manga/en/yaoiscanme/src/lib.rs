//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/yaoiscanme (YaoiScanMe.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.yaoiscanme",
        name: "YaoiScan (Unoriginal)",
        language: "en",
        origin: "https://yaoiscan.me",
        base: "https://yaoiscan.me",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "read",
            search: "q",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
