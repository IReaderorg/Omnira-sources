//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhuausunoriginal (ManhuaUSUnoriginal.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.manhuausunoriginal",
        name: "ManhuaUS (Unoriginal)",
        language: "en",
        origin: "https://manhuaus.club",
        base: "https://manhuaus.club",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            rows: "a.acard, .c-tabs-item__content",
            link: "a.acard, .post-title a",
            title: "h1.htitle",
            status: "",
            summary: "#syn",
            cover: ".hposter img",
            genres: ".hchips a.chip",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
