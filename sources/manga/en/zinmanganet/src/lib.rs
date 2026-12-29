//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/zinmanganet (ZinmangaNet.kt) and lib-multisrc/zinmangaart.
use mihon_madara::{Guest, Profile, Site};
use mihon_zinmangaart::ZinMangaArt;

struct Provider;

impl Profile for Provider {
    type Family = ZinMangaArt;
    const SITE: Site = Site {
        id: "org.omnira.en.zinmanganet",
        name: "Zinmanga.net",
        language: "en",
        origin: "https://www.zinmanga.net",
        base: "https://www.zinmanga.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZinMangaArt {
            legacy_chapter_slug: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
