//! Rust adaptation of src/all/mitaku. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.mitaku",
    name: "Mitaku",
    lang: "multi",
    origins: &["https://mitaku.net"],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Mature illustrated posts with a single issue per work.",
};

#[derive(Default)]
struct Provider;

impl mihon_issue::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const MODE: mihon_issue::Mode = mihon_issue::Mode::Mitaku;
    const LANG: omnira_source_sdk::templates::catalog::Select<'static> =
        omnira_source_sdk::templates::catalog::Select {
            id: "lang",
            label: "Language",
            options: &[("multi", "multi")],
        };
}

type Extension = Guest<mihon_issue::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
