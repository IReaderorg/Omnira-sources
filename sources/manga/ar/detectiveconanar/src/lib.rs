//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/detectiveconanar (DetectiveConanAr.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.detectiveconanar",
        name: "شبكة كونان العربية",
        language: "ar",
        origin: "https://manga.detectiveconanar.com",
        base: "https://manga.detectiveconanar.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
