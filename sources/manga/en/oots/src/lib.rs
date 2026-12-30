//! Rust adaptation of src/en/oots. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.oots",
    name: "The Order Of The Stick (OOTS)",
    lang: "en",
    origins: &["https://www.giantitp.com", "https://i.giantitp.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Having fun with games.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Oots;
    const AUTHOR: &'static str = "Rich Burlew";
    const COVER: &'static str = "https://i.giantitp.com/redesign/Icon_Comics_OOTS.gif";
    const INDEX: &'static str = "/comics/oots.html";
    const ROWS: Option<&'static str> = Some("p.ComicList a");
    const IMAGES: &'static str = "td[align='center'] > img";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
