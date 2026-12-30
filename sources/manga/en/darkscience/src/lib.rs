//! Rust adaptation of src/en/darkscience. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.darkscience",
    name: "Dark Science",
    lang: "en",
    origins: &["https://dresdencodak.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Dark Science from Dresden Codak.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Dark;
    const AUTHOR: &'static str = "Sen (A. Senna Diaz)";
    const COVER: &'static str =
        "https://dresdencodak.com/wp-content/uploads/2019/03/DC_CastIcon_Kimiko.png";
    const INDEX: &'static str = "/category/darkscience/";
    const ROWS: Option<&'static str> = Some("#content article header > h2 > a");
    const IMAGES: &'static str = "article.post img.aligncenter";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
