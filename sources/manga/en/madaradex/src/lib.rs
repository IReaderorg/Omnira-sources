//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/madaradex (Dto.kt, MadaraDex.kt, ReaderInterceptor.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.madaradex",
        name: "MadaraDex",
        language: "en",
        origin: "https://madaradex.org",
        base: "https://madaradex.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjaxPaginated,
            directory: "all",
            rows: "article.mdxr-card",
            link: "h3 a",
            next: "a[rel=next]",
            title: "#mdxr-series-title",
            status: "[data-detail-field='status']",
            author: "[data-detail-field='author'] a",
            artist: "[data-detail-field='artist'] a",
            summary: "#mdxr-summary-text",
            cover: ".mdxr-series-cover img",
            genres: "[data-term-group='genres'] a.mdxr-detail-term",
            tags: "[data-term-group='tags'] a.mdxr-detail-term",
            chapter_title: ".mdxr-chapter-name",
            chapter_date: "time.chapter-release-date",
            page_param: "mdxr_chapter_page",
            route: "madaradex",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
