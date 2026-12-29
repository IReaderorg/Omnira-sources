//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/lovesjanescans (LovesjaneScans.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.lovesjanescans",
        name: "Lovesjane Scans",
        language: "en",
        origin: "https://lovesjane.site",
        base: "https://lovesjane.site",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
