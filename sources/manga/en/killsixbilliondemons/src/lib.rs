//! See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Books;
impl mihon_strips::Config for Books {
    const MODE: mihon_strips::Mode = mihon_strips::Mode::Demons;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.killsixbilliondemons",
            name: "Kill Six Billion Demons",
            lang: "en",
            kind: "manga",
            origins: &["https://killsixbilliondemons.com"],
            latest: false,
            direction: "ltr",
            nsfw: false,
            description: "Abbadon’s archive by book and chapter.",
        }
    }
}
type Extension = Guest<mihon_strips::Archive<Books>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
