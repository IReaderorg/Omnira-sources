//! Rust adaptation of src/en/gwtb. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.gwtb",
    name: "Gone with the Blastwave",
    lang: "en",
    origins: &["https://www.blastwave-comic.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Because war can be boring too.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Blastwave;
    const AUTHOR: &'static str = "Kimmo Lemetti";
    const COVER: &'static str = "https://www.blastwave-comic.com/images/yarr.jpg";
    const INDEX: &'static str = "/index.php";
    const ROWS: Option<&'static str> = Some(".fall > option:not(:first-child)");
    const IMAGES: &'static str = ".comic_title + img";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
