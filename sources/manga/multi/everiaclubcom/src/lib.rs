//! Rust adaptation of src/all/everiaclubcom. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.everiaclubcom",
    name: "EveriaClub (unoriginal)",
    lang: "multi",
    origins: &["https://www.everiaclub.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Mature gallery articles and ordered page links.",
};

#[derive(Default)]
struct Provider;

impl mihon_blog::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const MODE: mihon_blog::Mode = mihon_blog::Mode::Com;
    const CATEGORY: omnira_source_sdk::templates::catalog::Select<'static> =
        omnira_source_sdk::templates::catalog::Select {
            id: "category",
            label: "Category",
            options: &[
                ("Any", ""),
                ("Gravure", "Gravure.html"),
                ("Japan", "Japan.html"),
                ("Korea", "Korea.html"),
                ("Thailand", "Thailand.html"),
                ("Chinese", "Chinese.html"),
                ("Cosplay", "Cosplay.html"),
            ],
        };
}

type Extension = Guest<mihon_blog::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
