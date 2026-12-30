//! Rust adaptation of src/en/loadingartist. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.loadingartist",
    name: "Loading Artist",
    lang: "en",
    origins: &["https://loadingartist.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Loading Artist comics, games and illustrations.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Loading;
    const AUTHOR: &'static str = "Loading Artist";
    const COVER: &'static str = "https://loadingartist.com/img/bg/logo-text_dark.png";
    const INDEX: &'static str = "/search.json";
    const ROWS: Option<&'static str> = None;
    const IMAGES: &'static str = "div.main-image-container img";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
