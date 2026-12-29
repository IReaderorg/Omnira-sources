//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/fourporncomic (FourPornComic.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.fourporncomic",
        name: "4PornComic",
        language: "en",
        origin: "https://4porncomic.com",
        base: "https://4porncomic.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "comic",
            search: "q",
            popular: "porn-comics",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
