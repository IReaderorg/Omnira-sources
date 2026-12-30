//! See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Books;
impl mihon_strips::Config for Books {
    const MODE: mihon_strips::Mode = mihon_strips::Mode::Roved;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.irovedout",
            name: "I Roved Out",
            lang: "en",
            kind: "manga",
            origins: &["https://www.irovedout.com", "https://i.ibb.co"],
            latest: false,
            direction: "ltr",
            nsfw: true,
            description: "I Roved Out book and chapter archive.",
        }
    }
}
type Extension = Guest<mihon_strips::Archive<Books>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
