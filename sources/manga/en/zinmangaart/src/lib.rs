//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/zinmangaart (ZinMangaArt.kt) and lib-multisrc/zinmangaart.
use mihon_madara::{Guest, Profile, Site};
use mihon_zinmangaart::ZinMangaArt;

struct Provider;

impl Profile for Provider {
    type Family = ZinMangaArt;
    const SITE: Site = Site {
        id: "org.omnira.en.zinmangaart",
        name: "ZinManga.art",
        language: "en",
        origin: "https://www.zinmanga.art",
        base: "https://www.zinmanga.art",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZinMangaArt::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
