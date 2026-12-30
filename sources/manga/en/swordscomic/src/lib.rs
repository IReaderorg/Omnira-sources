//! Rust adaptation of src/en/swordscomic. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.swordscomic",
    name: "Swords Comic",
    lang: "en",
    origins: &["https://swordscomic.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "A webcomic about swords and the heroes who wield them.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Swords;
    const AUTHOR: &'static str = "Matthew Wills";
    const COVER: &'static str = "https://swordscomic.com/media/ArgoksEdgeEmote.png";
    const INDEX: &'static str = "/archive/pages/";
    const ROWS: Option<&'static str> = Some("a.archive-tile");
    const IMAGES: &'static str = "img#comic-image";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
