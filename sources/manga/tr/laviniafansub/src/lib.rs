//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/laviniafansub (LaviniaFansub.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.laviniafansub",
        name: "Lavinia Fansub",
        language: "tr",
        origin: "https://laviniafansub.my",
        base: "https://laviniafansub.my",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            chapter_link: "a:not(:has(img))",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
