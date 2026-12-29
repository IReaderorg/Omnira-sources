//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/harimangauscom (HariMangaUsCom.kt) and lib-multisrc/zinmangaart.
use mihon_madara::{Guest, Profile, Site};
use mihon_zinmangaart::ZinMangaArt;

struct Provider;

impl Profile for Provider {
    type Family = ZinMangaArt;
    const SITE: Site = Site {
        id: "org.omnira.en.harimangauscom",
        name: "HariManga.us.com",
        language: "en",
        origin: "https://www.harimanga.us.com",
        base: "https://www.harimanga.us.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZinMangaArt {
            home: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
