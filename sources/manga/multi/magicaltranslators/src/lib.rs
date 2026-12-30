//! Rust adaptation of src/all/magicaltranslators and lib-multisrc/guya. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.magicaltranslators",
    name: "Magical Translators",
    lang: "multi",
    origins: &["https://mahoushoujobu.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Manga editions and scanlation groups from the public Guya reader API.",
};

#[derive(Default)]
struct Provider;

impl mihon_guya::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }

    fn language(slug: &str) -> &'static str {
        if slug.ends_with("-ES") {
            "es"
        } else if slug.ends_with("-PL") {
            "pl"
        } else {
            "en"
        }
    }

    const LANGUAGES: &'static [&'static str] = &["en", "es", "pl"];
}

type Extension = Guest<mihon_guya::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
