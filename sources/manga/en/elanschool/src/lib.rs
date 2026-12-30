//! Rust adaptation of src/en/elanschool. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.elanschool",
    name: "Elan School",
    lang: "en",
    origins: &["https://elan.school"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Elan School by Joe Nobody.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Elan;
    const AUTHOR: &'static str = "Joe Nobody";
    const COVER: &'static str =
        "https://elan.school/wp-content/uploads/2018/11/The-Elan-School-Comic-1cNEW-1-768x1491.jpg";
    const INDEX: &'static str = "/chapters/?dps_paged=1";
    const ROWS: Option<&'static str> = Some("div.listing-item > a.title");
    const IMAGES: &'static str = "img[data-orig-file]:not(a img)";
}

type Extension = Guest<mihon_archive::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
