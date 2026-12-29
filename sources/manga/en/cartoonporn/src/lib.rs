//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/cartoonporn (CartoonPorn.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.cartoonporn",
        name: "CartoonPorn",
        language: "en",
        origin: "https://cartoonporn.to",
        base: "https://cartoonporn.to",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "porncomic",
            rows: "div.item_content, div.item-thumb",
            title: "h1.comic-hero__title",
            artist: ".meta-tag--artist",
            cover: ".comic-hero__image-wrap img",
            genres: ".meta-tag--genre",
            route: "cartoonporn",
            link: "a[href*='/porncomic/']",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
