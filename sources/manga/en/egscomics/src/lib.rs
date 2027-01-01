//! Rust adaptation of src/en/egscomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.egscomics",
    name: "El Goonish Shive",
    lang: "en",
    origins: &["https://www.egscomics.com", "https://static.tumblr.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Comedy and supernatural drama by Dan Shive. Recommended for ages thirteen and up.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Egs;
    const AUTHOR: &'static str = "Dan Shive";
    const COVER: &'static str = "https://static.tumblr.com/8cee5e83d26a8a96ad5e51b67f2e340e/j8ipbno/fXFoj0zh9/tumblr_static_1f2fhwjyya74gsgs888g8k880.png";
    const INDEX: &'static str = "/comic/archive";
    const ROWS: Option<&'static str> = Some("select[name='comic'] option[value]");
    const IMAGES: &'static str = "#cc-comic";
}

type Extension = Guest<mihon_archive::ListedSingleImage<Provider>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
