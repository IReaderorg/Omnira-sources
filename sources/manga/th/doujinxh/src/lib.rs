//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/doujinxh (DoujinxH.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.doujinxh",
        name: "Doujinx-H",
        language: "th",
        origin: "https://doujinx-h.com",
        base: "https://doujinx-h.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "doujin",
            genre: "doujin-genre",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
