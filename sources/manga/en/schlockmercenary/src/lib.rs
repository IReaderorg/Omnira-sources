//! See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Books;
impl mihon_strips::Config for Books {
    const MODE: mihon_strips::Mode = mihon_strips::Mode::Schlock;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.schlockmercenary",
            name: "Schlock Mercenary",
            lang: "en",
            kind: "manga",
            origins: &["https://www.schlockmercenary.com"],
            latest: false,
            direction: "ltr",
            nsfw: false,
            description: "Howard Tayler’s books and daily strips.",
        }
    }
}
type Extension = Guest<mihon_strips::Archive<Books>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
