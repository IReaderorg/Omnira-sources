//! Rust adaptation of Keiyoushi src/fr/blackarmy. See NOTICE.
use mihon_illustrated::*;

static SITE: Site = Site {
    id: "org.omnira.fr.blackarmy",
    name: "Black Army",
    lang: "fr",
    origins: &["https://blackarmy.fr"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Séries et chapitres publics du catalogue Black Army.",
};

mod reader;
type Extension = Guest<reader::Provider, 1>;
omnira_source_sdk::export_extended_source!(Extension);
