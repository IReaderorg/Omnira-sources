//! Rust adaptation of Keiyoushi src/fr/comicstracker. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.comicstracker",
    name: "Comics Tracker",
    lang: "fr",
    origins: &[
        "https://comics-tracker.net",
        "https://images.comics-tracker.net",
    ],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Éditions françaises de comics, classées par popularité et date de sortie.",
};

mod reader;
type Extension = Guest<reader::Provider, 1>;
omnira_source_sdk::export_extended_source!(Extension);
