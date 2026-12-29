//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/nijitranslations (NijiTranslations.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.nijitranslations",
        name: "Niji Translations",
        language: "ar",
        origin: "https://niji-translations.com",
        base: "https://niji-translations.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::AdminAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
