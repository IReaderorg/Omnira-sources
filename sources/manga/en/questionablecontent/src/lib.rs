//! Rust adaptation of src/en/questionablecontent. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.questionablecontent",
    name: "Questionable Content",
    lang: "en",
    origins: &["https://www.questionablecontent.net", "https://i.ibb.co"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Questionable Content by Jeph Jacques.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Qc;
    const AUTHOR: &'static str = "Jeph Jacques";
    const COVER: &'static str = "https://i.ibb.co/ZVL9ncS/qc-teh.png";
    const INDEX: &'static str = "/archive.php";
    const ROWS: Option<&'static str> = Some("div#container a[href^='view.php?comic=']");
    const IMAGES: &'static str = "#strip";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
