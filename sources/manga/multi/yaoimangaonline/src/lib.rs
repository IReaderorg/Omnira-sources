//! See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Online;
impl mihon_herald::Config for Online {
    const LOTUS: bool = false;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.yaoimangaonline",
            name: "Yaoi Manga Online",
            lang: "multi",
            kind: "manga",
            origins: &["https://yaoimangaonline.com"],
            latest: false,
            direction: "rtl",
            nsfw: true,
            description: "Yaoi Manga Online language archives and chapters.",
        }
    }
}
type Extension = Guest<mihon_herald::Herald<Online>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
