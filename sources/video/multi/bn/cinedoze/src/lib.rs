// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{
    Guest,
    web::{Field, Hosted, Result, Row, field, rows},
};

struct Registration;
impl Portal for Registration {
    const ID: &'static str = "org.omnira.bn.cinedoze";
    const KEY: &'static str = "cinedoze";
    const NAME: &'static str = "CineDoze";
    const LANG: &'static str = "bn";
    const BASE: &'static str = "https://cinedoze.me";
    const INFO: &'static str = "ছবি বা পর্ব বেছে নিন। ফাইল দেখার জন্য প্রতিটি সার্ভারের অনুমতি আলাদা।";
    const NSFW: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest"),
        ("bangla-dubbed", "Bangla Dubbed"),
        ("bengali-movies", "Bengali Movies"),
        ("dual-multi-audio-movies", "Dual/Multi Audio"),
        ("tv-series-shows", "TV Series & Shows"),
        ("bollywood-movies", "Bollywood Movies"),
        ("hollywood-movies", "Hollywood Movies"),
        ("hindi-dubbed", "Hindi Dubbed"),
        ("tamil-movies", "Tamil Movies"),
        ("telugu-movies", "Telugu Movies"),
        ("korean-movies-drama", "Korean Movies & Drama"),
        ("web-series", "Web Series"),
        ("animation", "Animation"),
        ("horror", "Horror"),
    ];
    const ALLOW_SUBFOLDERS: bool = true;
    const HOME: &'static str = "movies/";
    const SECTION: &'static str = "genre";
    const NEXT: &'static str =
        "link[rel=next],.pagination a#nextpagination,.pagination a.arrow_pag";
    const CARDS: &'static str = "article.item";
    const SEARCH_CARDS: &'static str = ".result-item article";
    const FIELDS: &'static [Field] = &[
        (
            ".data h3 a,.poster a,.image a,.details .title a,a[href]",
            "href",
        ),
        (".data h3.title,.data h3 a,.details .title a,h3", ""),
        ("img", "data-src"),
        ("img", "alt"),
        ("img", "data-lazy-src"),
        ("a[href]", ""),
        ("img", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        (".sheader .data h1,h1", ""),
        (".wp-content p", ""),
        ("meta[property='og:image']", "content"),
        ("h1", ""),
        (".sheader .poster img", "src"),
    ];
    const TAGS: Option<&'static str> = Some(".sgeneros a");
    const ANCHORS: &'static str = ".links_table tbody tr";
    const DIRECTORY: Option<(&'static str, &'static str)> =
        Some(("links/", "a#link[href],.boton a[href],a.btn[href]"));
    const PLAYERS: &'static [&'static str] = &["GDFlix", "MultiCloud"];

    fn controls(body: &str) -> Result<Vec<Row>> {
        let button = film_controls::public_control("td a[href]");
        let entries = omnira_source_sdk::host::utilities::html_rows(
            body,
            Self::ANCHORS,
            &[
                (&button, "href"),
                (&button, ""),
                ("td:nth-child(2)", ""),
                ("td:nth-child(3)", ""),
                ("td:nth-child(4)", ""),
                (&button, "title"),
                ("td a[href]", "href"),
            ],
            512,
        )
        .map_err(|_| omnira_source_sdk::capabilities::Failure::InvalidResponse)?;
        if let Some(downloads) = table_downloads(entries) {
            return Ok(downloads);
        }
        let mut fallback = Vec::new();
        for root in [".wp-content a[href*='/links/']", "#download a[href]"] {
            let selector = film_controls::public_control(&format!("{root}:not(.links_table *)"));
            for row in rows(
                body,
                &selector,
                &[("", "href"), ("", ""), ("", "title")],
                128,
            )? {
                // An unlabeled same-site directory can expose its own labels.
                // The shared resolver rejects unlabeled external files.
                if field(&row, 1).is_none() && field(&row, 2).is_none() {
                    fallback.push(row);
                } else if let (Some(url), Some(label)) = (field(&row, 0), download_label(&row, 2)) {
                    fallback.push(vec![Some(url.to_owned()), Some(label.to_owned())]);
                }
            }
        }
        Ok(fallback)
    }
}

// None allows the article's public fallback. A restricted table is
// authoritative even when no public rendition remains.
fn table_downloads(entries: Vec<Row>) -> Option<Vec<Row>> {
    let mut downloads = Vec::new();
    let mut restricted = false;
    for row in entries {
        let Some(url) = field(&row, 0) else {
            // A denied table control cannot be replaced with a mirrored
            // footer link. The unfiltered href is only a presence check.
            restricted |= field(&row, 6).is_some();
            continue;
        };
        let Some(label) = download_label(&row, 5) else {
            continue;
        };
        let text = std::iter::once(label)
            .chain((2..=4).filter_map(|i| field(&row, i)))
            .collect::<Vec<_>>()
            .join(" ");
        downloads.push(vec![Some(url.to_owned()), Some(text)]);
    }
    (restricted || !downloads.is_empty()).then_some(downloads)
}

fn download_label(row: &Row, title_col: usize) -> Option<&str> {
    let text = field(row, 1);
    let title = field(row, title_col);
    for label in [text, title].into_iter().flatten() {
        let lower = label.to_ascii_lowercase();
        if lower.contains("watch") || lower.contains("trailer") {
            return None;
        }
    }
    text.or(title)
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_rows_allow_fallback_but_denied_rows_do_not() {
        let mut row = vec![None; 7];
        row[6] = Some("file".to_owned());
        assert_eq!(table_downloads(vec![row.clone()]), Some(vec![]));
        row[0] = row[6].clone();
        row[5] = Some("TRAILER".to_owned());
        assert_eq!(table_downloads(vec![row.clone()]), None);
        row[5] = Some("Download".to_owned());
        row[2] = Some("720p".to_owned());
        row[3] = Some("Bangla".to_owned());
        row[4] = Some("E3".to_owned());
        assert_eq!(
            table_downloads(vec![row]),
            Some(vec![vec![
                Some("file".to_owned()),
                Some("Download 720p Bangla E3".to_owned())
            ]])
        );
    }
}
