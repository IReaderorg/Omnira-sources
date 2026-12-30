//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/dragontranslationorg (DragonTranslationOrg.kt, Dto.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.dragontranslationorg",
        name: "DragonTranslation.org",
        language: "es",
        origin: "https://dragontranslation.org",
        base: "https://dragontranslation.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            rows: "a:has(img.wp-post-image)",
            link: "a",
            title: ".type-wp-manga h1",
            status: "",
            summary: "div:has(> p):has(+ button)",
            cover: "img.wp-post-image",
            genres: "div > a[href*='/manga-genre/']",
            pages: "img.wp-manga-chapter-img",
            route: "dragontranslationorg",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
