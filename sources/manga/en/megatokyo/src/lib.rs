//! Rust adaptation of src/en/megatokyo. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.megatokyo",
    name: "Megatokyo",
    lang: "en",
    origins: &["https://megatokyo.com", "https://i.ibb.co"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Megatokyo by Fred Gallagher, in publication order.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Mega;
    const AUTHOR: &'static str = "Fred Gallagher";
    const COVER: &'static str = "https://i.ibb.co/yWQM1gY/megatokyo.png";
    const INDEX: &'static str = "/archive.php?list_by=date";
    const ROWS: Option<&'static str> = Some("div.content h2 + div ul li a[name]");
    const IMAGES: &'static str = "#strip img";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
