// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{
    Guest,
    web::{Field, Hosted, Result, Row, field, rows},
};

struct Registration;
impl Portal for Registration {
    const ID: &'static str = "org.omnira.hi.themoviesflix";
    const KEY: &'static str = "themoviesflix";
    const NAME: &'static str = "TheMoviesFlix";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://themoviesflix.wine";
    const INFO: &'static str = "फ़िल्म और एपिसोड की सूची में उपलब्ध सार्वजनिक फ़ाइल सर्वर चुनें।";
    const NSFW: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Updates"),
        ("hindi-movies", "Bollywood Movies"),
        ("hindi-dubbed-movies", "Hindi Dubbed Movies"),
        ("english-movies", "Hollywood Movies"),
        ("dual-audio-movies", "Dual Audio Movies"),
        ("south-movies", "South Movies"),
        ("web-series", "Web Series"),
        ("tv-shows", "TV Shows"),
        ("bengali-movies", "Bengali Movies"),
        ("tamil-movies", "Tamil Movies"),
        ("telegu-movies", "Telugu Movies"),
        ("malayalam-movies", "Malayalam Movies"),
        ("kannada-movies", "Kannada Movies"),
    ];
    const FULL_PAGE: Option<usize> = Some(15);
    const NEXT: &'static str = "a.next.page-numbers,link[rel=next],.nav-previous a";
    const CARDS: &'static str = ".latestPost.excerpt";
    const FIELDS: &'static [Field] = &[
        (".title.front-view-title a[href],a[href]", "href"),
        (".title.front-view-title a[href],a[href]", ""),
        ("img", "data-src"),
        (".title.front-view-title a[href],a[href]", "title"),
        ("img", "data-lazy-src"),
        ("img", "alt"),
        ("img", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        (".title.single-title.entry-title,h1", ""),
        (".thecontent.clearfix p", ""),
        (".thecontent.clearfix p img", "src"),
        ("h1", ""),
        ("meta[property='og:image']", "content"),
    ];
    const HEADINGS: Option<&'static str> =
        Some(".thecontent.clearfix > :is(p,h2,h3,h4,h5,h6,strong)");
    const ANCHORS: &'static str = ".thecontent.clearfix a[href]";
    const DIRECTORY: Option<(&'static str, &'static str)> = Some(("", "a.maxbutton[href]"));
    const PLAYERS: &'static [&'static str] = &["GDFlix", "HubCloud"];

    fn controls(body: &str) -> Result<Vec<Row>> {
        let mut offers = film_controls::buttons::<Self>(body)?;
        // A legacy intermediary is an explicit post control for this film.
        // Never use the historical .talk origin or accept a host rewrite.
        let control = format!(
            "a.maxbutton-6.maxbutton.maxbutton-post-button-1[href]{}",
            film_controls::PASSIVE,
        );
        for mut row in rows(body, &control, &[("", "href"), ("", "")], 32)? {
            let Some(url) = field(&row, 0) else { continue };
            if url
                .strip_prefix(Self::BASE)
                .is_some_and(|p| p.starts_with('/'))
            {
                row.extend([None, Some("directory".to_owned())]);
                offers.push(row);
            }
        }
        Ok(offers)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>, 3>);
