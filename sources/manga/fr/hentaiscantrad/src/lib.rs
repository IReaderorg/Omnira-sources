//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/hentaiscantrad (Dto.kt, HentaiScantrad.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.hentaiscantrad",
        name: "Hentai-Scantrad",
        language: "fr",
        origin: "https://hentai-scantrad.org",
        base: "https://hentai-scantrad.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            status: "",
            route: "hentaiscantrad",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
