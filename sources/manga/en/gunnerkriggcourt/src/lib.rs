//! Rust adaptation of src/en/gunnerkriggcourt. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.gunnerkriggcourt",
    name: "Gunnerkrigg Court",
    lang: "en",
    origins: &["https://www.gunnerkrigg.com", "https://i.imgur.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Science fantasy at a British boarding school, by Tom Siddell.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Gunner;
    const AUTHOR: &'static str = "Tom Siddell";
    const COVER: &'static str = "https://i.imgur.com/g2ukAIKh.jpg";
    const INDEX: &'static str = "/archives/";
    const ROWS: Option<&'static str> = Some("div.chapters option[value]");
    const IMAGES: &'static str = ".comic_image";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
