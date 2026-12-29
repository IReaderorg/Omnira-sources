//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/allporncomicsco (AllPornComicsCo.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.multi.allporncomicsco",
        name: "AllPornComics.co",
        language: "multi",
        origin: "https://allporncomics.co",
        base: "https://allporncomics.co",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            genre: "comic-genre",
            link: "h3 > a:not([target=_self]):last-of-type",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
