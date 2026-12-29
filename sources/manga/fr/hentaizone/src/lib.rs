//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/hentaizone (HentaiZone.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.hentaizone",
        name: "HentaiZone",
        language: "fr",
        origin: "https://hentaizone.xyz",
        base: "https://hentaizone.xyz",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "tous-les-mangas",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
