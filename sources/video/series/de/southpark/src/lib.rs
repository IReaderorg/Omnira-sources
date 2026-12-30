// SPDX-License-Identifier: GPL-3.0-or-later
//! Public episode pages and the broadcaster's own stitched HLS response.
//! Keep ad stitching intact. Never follow an iframe or a licence endpoint.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, get, get_timed, https,
    identifier, media_format, publication, text, video,
};
use omnira_source_sdk::{
    host::html::Node,
    protocol::{BookDetails, BookItem, BookPage},
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;
use std::collections::BTreeSet;

const WEB: &str = "https://www.southpark.de";
const PLAYER: &str = "https://topaz.viacomcbs.digital";
const MGID: &str = "mgid:arc:episode:shared.southpark.gsa.en:";
struct SouthPark;
type Guest = Video<SouthPark>;
omnira_source_sdk::export_extended_source!(Guest);

// Season keys from GermanProviders/Southpark.kt. Do not accept an arbitrary
// context identifier from the caller.
macro_rules! seasons {
    ($(($key:literal, $label:literal, $id:literal),)*) => {
        const LISTINGS: &[(&str,&str)] = &[$(($key, $label)),*];
        fn context(key: &str) -> Result<&'static str> {
            match key { $($key => Ok($id),)* _ => Err(Fail::Unsupported) }
        }
    };
}
seasons! {
    ("season-1", "Staffel 1", "25eeb8de-ed8e-11e0-aca6-0026b9414f30"),
    ("season-2", "Staffel 2", "25eeb97e-ed8e-11e0-aca6-0026b9414f30"),
    ("season-3", "Staffel 3", "25eeba14-ed8e-11e0-aca6-0026b9414f30"),
    ("season-4", "Staffel 4", "25eebaaa-ed8e-11e0-aca6-0026b9414f30"),
    ("season-5", "Staffel 5", "25eebb4a-ed8e-11e0-aca6-0026b9414f30"),
    ("season-6", "Staffel 6", "25eebbea-ed8e-11e0-aca6-0026b9414f30"),
    ("season-7", "Staffel 7", "25eebc76-ed8e-11e0-aca6-0026b9414f30"),
    ("season-8", "Staffel 8", "25eebd16-ed8e-11e0-aca6-0026b9414f30"),
    ("season-9", "Staffel 9", "25eec14e-ed8e-11e0-aca6-0026b9414f30"),
    ("season-10", "Staffel 10", "25eebdac-ed8e-11e0-aca6-0026b9414f30"),
    ("season-11", "Staffel 11", "25eebe42-ed8e-11e0-aca6-0026b9414f30"),
    ("season-12", "Staffel 12", "25eebeec-ed8e-11e0-aca6-0026b9414f30"),
    ("season-13", "Staffel 13", "25eebf82-ed8e-11e0-aca6-0026b9414f30"),
    ("season-14", "Staffel 14", "25eec018-ed8e-11e0-aca6-0026b9414f30"),
    ("season-15", "Staffel 15", "25eec0b8-ed8e-11e0-aca6-0026b9414f30"),
    ("season-16", "Staffel 16", "dc5c66e0-4a7c-4e74-8ef0-dff684353b8e"),
    ("season-17", "Staffel 17", "63a32034-1ea6-492d-b95b-9433e3f62f8d"),
    ("season-18", "Staffel 18", "c6cbd5e3-7eae-4cc3-94b7-119c8d412f99"),
    ("season-19", "Staffel 19", "19eabca7-b00f-4a06-ac66-c9529cef2834"),
    ("season-20", "Staffel 20", "879fd28e-c96b-4f9d-a437-e05c1bcf80aa"),
    ("season-21", "Staffel 21", "fb76a7de-1c31-4186-abf9-2be2e3af4312"),
    ("season-22", "Staffel 22", "896b2aa3-ac17-11e8-b956-70df2f866ace"),
    ("season-23", "Staffel 23", "26f238f8-b354-11e9-9fb2-70df2f866ace"),
    ("season-24", "Staffel 24", "3ab1469d-f582-11ea-834d-70df2f866ace"),
    ("season-25", "Staffel 25", "f7f6dc67-7d50-11ec-a4f1-70df2f866ace"),
    ("season-26", "Staffel 26", "948aa4df-9036-11ed-ad8e-0e40cf2fc285"),
    ("season-27", "Staffel 27", "40a55f82-213c-11f0-b405-16fff45bc035"),
}

fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn local(url: &str) -> Option<&str> {
    let path = url.strip_prefix(WEB).unwrap_or(url).strip_prefix('/')?;
    (!path.starts_with('/') && !path.contains(['?', '#'])).then_some(path)
}

fn episode(path: &str) -> bool {
    let pieces: Vec<_> = path.split('/').collect();
    path.len() <= 256
        && matches!(
            pieces.as_slice(),
            ["folgen" | "episodes", _, _] | ["en" | "de", "episodes" | "folgen", _, _]
        )
        && pieces.iter().all(|p| identifier(p) && !p.contains('.'))
}

fn cover(value: &Value) -> Option<String> {
    let url = format!("{WEB}/{}", local(value.as_str()?)?);
    https(&url)?;
    Some(url)
}

fn restricted(row: &Value) -> bool {
    [
        "drm",
        "license",
        "encrypted",
        "isGeoBlocked",
        "requiresAuth",
        "requiresSubscription",
        "requiresLogin",
        "isPreview",
        "isTrailer",
        "isLive",
        "locked",
        "protected",
        "error",
        "headers",
    ]
    .iter()
    .any(|k| !matches!(row[*k], Value::Null | Value::Bool(false)))
        || !matches!(row["isAccessibleForFree"], Value::Null | Value::Bool(true))
}

fn listing(raw: &str, search: bool) -> Result<BookPage> {
    let doc: Value = decode(raw)?;
    if restricted(&doc) || doc["isEpisodes"] == false {
        return Err(Fail::Permission);
    }
    let section = if search { &doc["response"] } else { &doc };
    if restricted(section) || section["isEpisodes"] == false {
        return Err(Fail::Permission);
    }
    let items = section["items"].as_array().ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books = items
        .iter()
        .take(256)
        .filter_map(|row| {
            let path = local(row["url"].as_str()?)?;
            if !episode(path) || restricted(row) || restricted(&row["media"]) {
                return None;
            }
            let meta = &row["meta"];
            let title = &meta["header"]["title"];
            let name = text(title.as_str().or_else(|| title["text"].as_str())?, 256)?;
            let subtitle = meta["subHeader"].as_str().and_then(|v| text(v, 128));
            let full = subtitle
                .map(|s| format!("{name} {s}"))
                .filter(|s| s.len() <= 256);
            seen.insert(path).then(|| BookItem {
                key: format!("{WEB}/{path}"),
                title: full.unwrap_or_else(|| name.into()),
                author: None,
                cover_url: cover(&row["media"]["image"]["url"]),
            })
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn load(path: &str) -> Result<Value> {
    if !episode(path) {
        return Err(Fail::Permission);
    }
    let body = get(&format!("{WEB}/{path}"))?;
    let doc = Node::parse(&body).map_err(|_| Fail::InvalidResponse)?;
    let scripts = doc
        .select("script[type='application/ld+json']")
        .map_err(|_| Fail::InvalidResponse)?;
    let mut found = None;
    for script in scripts {
        let data: Value = decode(&script.text())?;
        let nodes = data
            .as_array()
            .or_else(|| data["@graph"].as_array())
            .map_or(std::slice::from_ref(&data), Vec::as_slice);
        for row in nodes {
            if !matches!(row["@type"].as_str(), Some("TVEpisode" | "Episode")) {
                continue;
            }
            if row["url"].as_str().and_then(local) != Some(path) || found.is_some() {
                return Err(Fail::Stale);
            }
            if restricted(row) || restricted(&row["video"]) {
                return Err(Fail::Permission);
            }
            found = Some(row.clone());
        }
    }
    found.ok_or(Fail::Unavailable)
}

fn name(row: &Value) -> Result<&str> {
    row["name"]
        .as_str()
        .and_then(|v| text(v, 256))
        .ok_or(Fail::InvalidResponse)
}

fn stream(
    id: &str,
    data: &Value,
    clock: publication::ResponseTime,
    links: &mut Links,
) -> Result<()> {
    let stitched = &data["stitchedstream"];
    if restricted(data)
        || restricted(stitched)
        || !matches!(stitched["iframe"], Value::Null | Value::Bool(false))
    {
        return Err(Fail::Permission);
    }
    // Do not accept a different programme or a generic preview in place
    // of the selected episode.
    let matches = |v: &Value| {
        v.as_str()
            .is_some_and(|s| s.strip_prefix(MGID).unwrap_or(s) == id)
    };
    if let Some(doc) = data["documentid"].as_str()
        && (doc.starts_with(MGID) || uuid(doc))
        && !matches(&data["documentid"])
    {
        return Err(Fail::Stale);
    }
    if !data["content"].is_null() {
        let rows = data["content"].as_array().ok_or(Fail::Stale)?;
        if rows.len() != 1 || !matches(&rows[0]["id"]) {
            return Err(Fail::Stale);
        }
        if restricted(&rows[0]) {
            return Err(Fail::Permission);
        }
    } else if !matches(&data["documentid"]) {
        return Err(Fail::Stale);
    }
    if !stitched["renditioncount"].is_null()
        && !stitched["renditioncount"]
            .as_u64()
            .is_some_and(|count| count > 0)
    {
        return Err(Fail::Unavailable);
    }
    let url = stitched["source"]
        .as_str()
        .and_then(https)
        .ok_or(Fail::Unavailable)?;
    let manifest = stitched["manifesttype"].as_str().unwrap_or_default();
    if media_format(url, manifest) != Some("hls") {
        return Err(Fail::Unsupported);
    }
    // Topaz publishes a UTC timestamp and an epoch. Treat them as
    // independent upper bounds, without inferring a lifetime from the URL.
    let date = match &data["expirydate"] {
        Value::Null => None,
        Value::String(date) => clock.window(None, Some(date))?,
        _ => return Err(Fail::InvalidResponse),
    };
    let epoch = match &data["expirydateepoch"] {
        Value::Null => None,
        value => {
            let n = value
                .as_u64()
                .or_else(|| value.as_str()?.parse::<u64>().ok())
                .ok_or(Fail::InvalidResponse)?;
            let seconds = match n {
                1_000_000_000_000..=9_999_999_999_999 => n / 1000,
                1..=9_999_999_999 => n,
                _ => return Err(Fail::InvalidResponse),
            };
            clock.bounds(None, Some(seconds))?
        }
    };
    let end = date.into_iter().chain(epoch).min();
    let mut files = BroadcastFiles::until(end);
    files.offer(video("hls", "South Park HLS", url, "hls")?, None);
    files.publish(links)
}

impl Service for SouthPark {
    const VERSION: u32 = 1;
    const ID: &'static str = "org.omnira.de.southpark";
    const NAME: &'static str = "South Park";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str = "Staffeln und frei verfügbare Folgen von southpark.de mit gesonderter Freigabe des Videodienstes.";
    const SECTIONS: &'static [(&'static str, &'static str)] = LISTINGS;
    const ORIGINS: &'static [&'static str] = &[WEB];
    const PROVIDER: &'static str = "southpark";
    const RESOLVER: &'static str = PLAYER;
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] =
        &[publication::TIME_UTILITY];

    fn supports(id: &str, series: bool) -> bool {
        series && uuid(id)
    }
    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        let id = context(section)?;
        listing(
            &get(&format!(
                "{WEB}/en/api/context/mgid%3Aarc%3Aseason%3Asouthpark.intl%3A{id}/episode/1/1"
            ))?,
            false,
        )
    }
    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        listing(
            &get(&format!(
                "{WEB}/api/search?q={encoded}&activeTab=Episode&searchFilter=site&pageNumber=0&rowsPerPage=20"
            ))?,
            true,
        )
    }
    fn edition(path: &str) -> Result<Edition<'static>> {
        episode(path).then(Edition::series).ok_or(Fail::Permission)
    }
    fn details(path: &str) -> Result<BookDetails> {
        let row = load(path)?;
        Ok(BookDetails {
            key: format!("{WEB}/{path}"),
            title: name(&row)?.into(),
            author: None,
            cover_url: cover(&row["video"]["thumbnailUrl"]),
            description: row["description"]
                .as_str()
                .and_then(|s| text(s, 16384))
                .map(str::to_owned),
            status: None,
            genres: Vec::new(),
        })
    }
    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let row = load(path)?;
        if !row["video"].is_object() {
            return Err(Fail::Unavailable);
        }
        let id = row["@id"]
            .as_str()
            .filter(|s| uuid(s))
            .ok_or(Fail::InvalidResponse)?;
        let number = |v: &Value| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
        };
        Ok(vec![Programme {
            id: id.into(),
            title: name(&row)?.into(),
            number: number(&row["episodeNumber"]),
            season: number(&row["partOfSeason"]["seasonNumber"]),
        }])
    }
    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if !Self::supports(id, series) {
            return Err(Fail::Permission);
        }
        let (body, clock) = get_timed(&format!("{PLAYER}/topaz/api/{MGID}{id}/mica.json"))?;
        stream(id, &decode(&body)?, clock, links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_and_article_paths_are_bounded() {
        let ids: BTreeSet<_> = LISTINGS
            .iter()
            .map(|(key, _)| context(key).unwrap())
            .collect();
        assert_eq!(ids.len(), 27);
        assert!(ids.iter().all(|id| uuid(id)));
        assert!(episode("en/episodes/demo/title"));
        assert!(!episode("folgen/../other"));
        assert!(!episode("folgen/abc/other?next"));
        assert!(!SouthPark::supports("abc", true));
        assert!(cover(&Value::from("//other.example.org/i.jpg")).is_none());
    }
}
