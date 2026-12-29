//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/clanmanhwa (ClanManhwa.kt) and lib-multisrc/zinmangaart.
use mihon_madara::{Guest, Profile, Site};
use mihon_zinmangaart::ZinMangaArt;

struct Provider;

impl Profile for Provider {
    type Family = ZinMangaArt;
    const SITE: Site = Site {
        id: "org.omnira.en.clanmanhwa",
        name: "ClanManhwa",
        language: "en",
        origin: "https://www.clanmanhwa.com",
        base: "https://www.clanmanhwa.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZinMangaArt::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
