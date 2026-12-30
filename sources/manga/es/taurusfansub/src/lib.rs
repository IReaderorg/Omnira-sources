//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/taurusfansub (TaurusFansub.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.taurusfansub",
        name: "Taurus Fansub",
        language: "es",
        origin: "https://lectortaurus.com",
        base: "https://lectortaurus.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            title: "h1.post-title",
            status: "div.manga-status span:last-child",
            summary: "div.summary__content p",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
