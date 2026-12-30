//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/littletyrant (Dto.kt, ImageDecoderInterceptor.kt, LittleTyrant.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.littletyrant",
        name: "Little Tyrant",
        language: "pt-BR",
        origin: "https://tiraninha.world",
        base: "https://tiraninha.world",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            rows: "[id*='-entry-']",
            link: ".card-info a",
            status: "",
            author: "",
            artist: "",
            summary: ".summary-text-scroll",
            chapter_title: "[class*=-chapter-name]",
            chapter_date: "[class*=-chapter-date]",
            route: "littletyrant",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
