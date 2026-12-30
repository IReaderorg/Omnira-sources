//! Rust adaptation of src/all/everiaclub. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.everiaclub",
    name: "Everia.club",
    lang: "multi",
    origins: &["https://everia.club"],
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
    const MODE: mihon_blog::Mode = mihon_blog::Mode::Club;
    const CATEGORY: omnira_source_sdk::templates::catalog::Select<'static> =
        omnira_source_sdk::templates::catalog::Select {
            id: "category",
            label: "Category",
            options: &[("Any", "")],
        };
}

type Extension = Guest<mihon_blog::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
