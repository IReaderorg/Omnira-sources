//! Rust adaptation of src/en/existentialcomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.existentialcomics",
    name: "Existential Comics",
    lang: "en",
    origins: &[
        "https://existentialcomics.com",
        "https://i.ibb.co",
        "https://static.existentialcomics.com",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "A philosophy comic about the inevitable anguish of living a brief life in an absurd world. Also Jokes.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Existential;
    const AUTHOR: &'static str = "Corey Mohler";
    const COVER: &'static str = "https://i.ibb.co/pykMVYM/existential-comics.png";
    const INDEX: &'static str = "/archive/byDate";
    const ROWS: Option<&'static str> = Some("div#date-comics ul li a:first-of-type");
    const IMAGES: &'static str = ".comicImg";
}

type Extension = Guest<mihon_archive::Family<Provider>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
