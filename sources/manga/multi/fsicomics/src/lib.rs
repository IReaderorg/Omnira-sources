//! Rust adaptation of src/all/fsicomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.fsicomics",
    name: "FSI Comics",
    lang: "multi",
    origins: &[
        "https://fsicomics.com",
        "https://es.fsicomics.com",
        "https://de.fsicomics.com",
        "https://fr.fsicomics.com",
        "https://it.fsicomics.com",
        "https://pt.fsicomics.com",
    ],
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
    const MODE: mihon_issue::Mode = mihon_issue::Mode::Fsi;
    const LANG: omnira_source_sdk::templates::catalog::Select<'static> =
        omnira_source_sdk::templates::catalog::Select {
            id: "lang",
            label: "Language",
            options: &[
                ("en", "en"),
                ("es", "es"),
                ("de", "de"),
                ("fr", "fr"),
                ("it", "it"),
                ("pt-BR", "pt-BR"),
            ],
        };
}

type Extension = Guest<mihon_issue::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
