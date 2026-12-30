//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/topcomicpornonet (TopComicPornoNet.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.topcomicpornonet",
        name: "TopComicPorno.net",
        language: "es",
        origin: "https://topcomicporno.net",
        base: "https://topcomicporno.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            rows: "div.page-item-detail, .manga__item, .c-tabs-item__content, article.mq-card",
            search_rows: "article.mq-card",
            link: ".post-title a, a.mq-card-story",
            next: "a.next.page-numbers",
            title: "header.mq-series-heading h1",
            status: "span.mq-series-status",
            summary: "#mq-synopsis",
            cover: "a.mq-series-cover img",
            pages: "img.wp-manga-chapter-img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
