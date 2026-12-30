//! See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Lotus;
impl mihon_herald::Config for Lotus {
    const LOTUS: bool = true;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.mangalotus",
            name: "Manga Lotus (unoriginal)",
            lang: "multi",
            kind: "manga",
            origins: &["https://mangalotus.com"],
            latest: false,
            direction: "rtl",
            nsfw: true,
            description: "Manga Lotus language archives and chapters.",
        }
    }
}
type Extension = Guest<mihon_herald::Herald<Lotus>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
