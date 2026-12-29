//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwafan (ManhwaFan.kt) and lib-multisrc/zinmangaart.
//! Upstream Mihon IDs (attribution only): 3313733609433811176.
use mihon_madara::{Guest, Profile, Site};
use mihon_zinmangaart::ZinMangaArt;

struct Provider;

impl Profile for Provider {
    type Family = ZinMangaArt;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwafan",
        name: "ManhwaFan",
        language: "en",
        origin: "https://www.manhwafan.com",
        base: "https://www.manhwafan.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZinMangaArt {
            home: true,
            legacy_chapter_slug: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
