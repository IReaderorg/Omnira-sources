//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/pantheonscan (PantheonScan.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.pantheonscan",
        name: "Pantheon Scan",
        language: "fr",
        origin: "https://pantheon-scan.com",
        base: "https://pantheon-scan.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
