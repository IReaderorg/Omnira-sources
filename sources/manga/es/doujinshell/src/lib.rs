//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/doujinshell (DoujinsHell.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.doujinshell",
        name: "DoujinsHell",
        language: "es",
        origin: "https://doujinshell.net",
        base: "https://doujinshell.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "doujin",
            manga_only: false,
            chapters: "div.listing-chapters_wrap li.wp-manga-chapter",
            pages: ".reading-content img:not(.aligncenter)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
