// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{Guest, web::{Field, Hosted, Result, Row, field, rows}};

struct Registration;
impl Portal for Registration {
    const ID: &'static str = "org.omnira.en.movipk";
    const KEY: &'static str = "movipk";
    const NAME: &'static str = "MoviPK";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.movi.pk";
    const INFO: &'static str = "Choose a listed film or episode, then approve a supported file service separately.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("featured", "Featured"),
        ("latest", "Latest"),
        ("indian-movies", "Indian"),
        ("hollywood-hindi-dubbed-movies", "Hollywood Hindi Dubbed"),
        ("south-indian-hindi-dubbed-movies", "South Indian Hindi"),
        ("tv-series", "Web Series [Indian]"),
        ("web-series-hindi-dubbed", "Web Series [Dub]"),
        ("hollywood-movies", "Hollywood"),
        ("anime", "Anime"),
    ];
    const ALLOW_SUBFOLDERS: bool = true;
    const HOME: &'static str = "movies/";
    const SECTION: &'static str = "genre";
    const NEXT: &'static str = ".pagination a[rel=next],.pagination li.active + li a,link[rel=next]";
    const FULL_PAGE: Option<usize> = Some(20);
    const CARDS: &'static str = ".ml-mask.jt";
    const FIELDS: &'static [Field] = &[
        ("a[href]", "href"), ("a[href]", "oldtitle"), ("img", "data-original"),
        (".mli-info h2", ""), ("img", "data-src"), ("a[href]", "title"),
        ("img", "data-lazy-src"), ("img", "src"), ("", "href"), ("", "oldtitle"), ("", "title"),
    ];
    const DETAILS: &'static [Field] = &[
        (".mvic-desc > h3,h1", ""), ("p.f-desc", ""), (".mvi-content img[itemprop=image]", "data-original"),
        ("h1", ""), (".mvi-content img[itemprop=image],img.hidden.lazyload,img.hidden[itemprop=image]", "src"),
    ];
    const TAGS: Option<&'static str> = Some(".mvici-left a[href*='/genre/']");
    const ANCHORS: &'static str = "div.btn-group.embed-selector a.lnk-lnk[href]";
    const PLAYERS: &'static [&'static str] = &["Vidoza", "Videzz", "4Shared"];

    fn controls(body: &str) -> Result<Vec<Row>> {
        let query = format!("{}{}", Self::ANCHORS, film_controls::PASSIVE);
        let rows_live = rows(body, &query, &[("", "href"), (".lnk-dl", ""), ("", "")], 512)?;
        if !rows_live.is_empty() {
            return Ok(rows_live.into_iter().map(|row| {
                vec![row[0].clone(), field(&row, 1).or_else(|| field(&row, 2)).map(str::to_owned)]
            }).collect());
        }
        // No title/episode inference from the frame. Do not replace domains
        // or turn a /v/ URL into an embed. Only accept an installed service.
        if !rows(body, Self::ANCHORS, &[("", "href")], 512)?.is_empty() {
            return Ok(Vec::new());
        }
        let frames = format!("#player2 iframe:not([srcdoc]){}", film_controls::PASSIVE);
        Ok(rows(body, &frames, &[("", "data-src"), ("", "src"), ("", "title")], 32)?
            .into_iter().filter_map(|row| {
                let url = field(&row, 0).or_else(|| field(&row, 1))?;
                Some(vec![Some(url.to_owned()), Some(field(&row, 2).unwrap_or("Player").to_owned())])
            }).collect())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>>);
