//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangaforfreecom (Mangaforfreecom.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangaforfreecom",
        name: "Mangaforfree.com",
        language: "en",
        origin: "https://mangaforfree.com",
        base: "https://mangaforfree.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjaxPaginated,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
