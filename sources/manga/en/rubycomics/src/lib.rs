//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/rubycomics (RubyComics.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.rubycomics",
        name: "Ruby Comics",
        language: "en",
        origin: "https://rubycomics.net",
        base: "https://rubycomics.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            template: "wp-manga/content/content-archive",
            summary: "div.description-summary div.limit-html",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
