//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/yuriverso (YuriOnAir.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 4476506734614164770.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.yuriverso",
        name: "Yuri on Air",
        language: "pt-BR",
        origin: "https://yurionair.top",
        base: "https://yurionair.top",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            genre: "manga-genero",
            link: ".post-title a:not(:has(.manga-title-badges))",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
