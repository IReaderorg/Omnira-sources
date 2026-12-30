// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{
    Guest,
    web::{Field, Hosted, Result, Row, field, rows},
};

struct Registration;
impl Portal for Registration {
    const ID: &'static str = "org.omnira.en.movipk";
    const KEY: &'static str = "movipk";
    const NAME: &'static str = "MoviPK";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.movi.pk";
    const INFO: &'static str =
        "Choose a listed film or episode, then approve a supported file service separately.";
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
    const NEXT: &'static str =
        ".pagination a[rel=next],.pagination li.active + li a,link[rel=next]";
    const FULL_PAGE: Option<usize> = Some(20);
    const CARDS: &'static str = ".ml-mask.jt";
    const FIELDS: &'static [Field] = &[
        ("a[href]", "href"),
        ("a[href]", "oldtitle"),
        ("img", "data-original"),
        (".mli-info h2", ""),
        ("img", "data-src"),
        ("a[href]", "title"),
        ("img", "data-lazy-src"),
        ("img", "src"),
        ("", "href"),
        ("", "oldtitle"),
        ("", "title"),
    ];
    const DETAILS: &'static [Field] = &[
        (".mvic-desc > h3,h1", ""),
        ("p.f-desc", ""),
        (".mvi-content img[itemprop=image]", "data-original"),
        ("h1", ""),
        (
            ".mvi-content img[itemprop=image],img.hidden.lazyload,img.hidden[itemprop=image]",
            "src",
        ),
    ];
    const TAGS: Option<&'static str> = Some(".mvici-left a[href*='/genre/']");
    const ANCHORS: &'static str = "div.btn-group.embed-selector a.lnk-lnk[href]";
    const PLAYERS: &'static [&'static str] = &["Vidoza", "Videzz", "4Shared"];

    fn controls(body: &str) -> Result<Vec<Row>> {
        // Apply every former parent and link guard with a single ancestor
        // test. Repeating both long selectors exceeded the host's 512 bytes.
        let public = |selector: &str| {
            let blocked = concat!(
                "[onclick],[hidden],[download],[data-drm],[data-license],[data-key],",
                "[data-cookie],[data-referer],[data-headers],[data-encrypted],",
                "[aria-disabled=true],[rel=sponsored],[data-locked],[data-premium],",
                ".locked,.disabled,.premium"
            );
            format!("{selector}:not({blocked}):not(:is({blocked}) *)")
        };
        let query = public(Self::ANCHORS);
        let rows_live = rows(
            body,
            &query,
            &[("", "href"), (".lnk-dl", ""), ("", ""), ("", "title")],
            512,
        )?;
        if !rows_live.is_empty() {
            return Ok(rows_live
                .iter()
                .filter_map(|row| {
                    control(
                        field(row, 0)?,
                        [field(row, 1), field(row, 2), field(row, 3)],
                    )
                })
                .collect());
        }
        // No title/episode inference from the frame. Do not replace domains
        // or turn a /v/ URL into an embed. Only accept an installed service.
        if !rows(body, Self::ANCHORS, &[("", "href")], 512)?.is_empty() {
            return Ok(Vec::new());
        }
        let frames = public("#player2 iframe:not([srcdoc]):not(.ad)");
        Ok(rows(
            body,
            &frames,
            &[("", "data-src"), ("", "src"), ("", "title")],
            32,
        )?
        .into_iter()
        .filter_map(|row| {
            let url = field(&row, 0)
                .filter(|s| *s != "about:blank")
                .or_else(|| field(&row, 1))?;
            control(url, [Some(field(&row, 2).unwrap_or("Player")), None, None])
        })
        .collect())
    }
}

fn control(url: &str, labels: [Option<&str>; 3]) -> Option<Row> {
    use film_controls::coordinate::Slot;

    // Keep .lnk-dl as the primary coordinate, without losing a quality,
    // language or exclusion on the enclosing control. Conflicting numbers
    // and ranges must never become a different episode on re-selection.
    let mut slot = Slot::default();
    let mut parts = Vec::new();
    for label in labels.into_iter().flatten() {
        slot = slot.constrain(Slot::parse(label)?)?;
        if !parts.contains(&label) {
            parts.push(label);
        }
    }
    let hint = parts.join(" ");
    if hint.is_empty() || Slot::parse(&hint)? != slot {
        return None;
    }
    // The enclosing page is HTTPS. The shared registry still checks
    // the exact service, path and identifier before issuing any choice.
    let url = if url.starts_with("//") && !url.starts_with("///") {
        format!("https:{url}")
    } else {
        url.strip_prefix("https://")?;
        url.to_owned()
    };
    Some(vec![Some(url), Some(hint)])
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>, 3>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_control_metadata_and_reject_incompatible_episode_labels() {
        let address = "//media.example.test/embed-example.html";
        let row = control(
            address,
            [Some("Ep 2"), Some("Ep 2 Hindi 720p"), Some("S1E2")],
        )
        .expect("compatible labels for the selected episode");
        assert_eq!(
            field(&row, 0),
            Some("https://media.example.test/embed-example.html")
        );
        assert!(
            field(&row, 1)
                .expect("episode control label")
                .contains("Hindi 720p")
        );
        for bad in [
            "Episode 3",
            "Season 2 Episode 4",
            "Locked",
            "Trailer",
            "Episode 2-5",
        ] {
            assert!(control(address, [Some("Ep 2"), Some(bad), None]).is_none());
        }
        assert!(
            control(
                "http://media.example.test/file",
                [Some("Episode 2"), None, None]
            )
            .is_none()
        );
    }
}
