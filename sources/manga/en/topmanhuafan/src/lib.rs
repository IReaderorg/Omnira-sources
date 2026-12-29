//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/topmanhuafan (TopManhuaFan.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.topmanhuafan",
        name: "TopManhua.fan",
        language: "en",
        origin: "https://www.topmanhua.fan",
        base: "https://www.topmanhua.fan",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "manhua",
            chapters: "div.wp-manga-chapter",
            route: "topmanhuafan",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
