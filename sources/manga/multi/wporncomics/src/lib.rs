//! Rust adaptation of src/all/wporncomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.wporncomics",
    name: "W Porn Comics",
    lang: "multi",
    origins: &[
        "https://wporncomics.com",
        "https://es.wporncomics.com",
        "https://de.wporncomics.com",
        "https://pt.wporncomics.com",
    ],
    nsfw: true,
    latest: true,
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
    const MODE: mihon_issue::Mode = mihon_issue::Mode::Wpc;
    const LANG: omnira_source_sdk::templates::catalog::Select<'static> =
        omnira_source_sdk::templates::catalog::Select {
            id: "lang",
            label: "Language",
            options: &[("en", "en"), ("es", "es"), ("de", "de"), ("pt-BR", "pt-BR")],
        };
}

type Extension = Guest<mihon_issue::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
