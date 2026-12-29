//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mangahubfr (MangaHubFr.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.mangahubfr",
        name: "MangaHub.fr",
        language: "fr",
        origin: "https://mangahub.fr",
        base: "https://mangahub.fr",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            chapters: "li.wp-manga-chapter:not(.vip-permission)",
            route: "mangahubfr",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
