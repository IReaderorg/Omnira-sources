//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/leermanhwas (Leermanhwas.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.es.leermanhwas",
        name: "LeerManhwas",
        language: "es",
        origin: "https://leermanhwas.com",
        base: "https://leermanhwas.com",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "manhwa",
            search: "s",
            spanish: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
