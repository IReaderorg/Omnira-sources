//! Rust adaptation of src/fr/mangasoriginesst and lib-multisrc/crunchyscanst. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.mangasoriginesst",
    name: "Mangas Origines (unoriginal)",
    lang: "fr",
    origins: &["https://mangas-origines.st"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Catalogue et lecture des chapitres publics de mangas-origines.st.",
};

#[derive(Default)]
struct Provider;

impl mihon_crunchyscanst::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_crunchyscanst::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
