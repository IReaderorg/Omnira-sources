//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/borutoexplorer (BorutoExplorer.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.borutoexplorer",
        name: "Boruto Explorer",
        language: "pt-BR",
        origin: "https://leitor.borutoexplorer.com.br",
        base: "https://leitor.borutoexplorer.com.br",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
