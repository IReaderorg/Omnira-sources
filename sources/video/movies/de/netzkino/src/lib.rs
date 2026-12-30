// SPDX-License-Identifier: GPL-3.0-or-later
//! NetzkinoProvider (GermanProviders). Use only public, unencumbered film
//! records. The API supplies slugs, never a host or a request header.
use europe_video::{
    Fail, Programme, Result, Service, Video, decode, get, get_projected, identifier, text, video,
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookItem, BookPage},
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hasher};

const API: &str = "https://api.netzkino.de.simplecache.net";
const FILES: &str = "https://pmd.netzkino-seite.netzkino.de";
const MOVIES: &str = "capi-2.0a/movies/";
struct Netzkino;
type Guest = Video<Netzkino>;
omnira_source_sdk::export_extended_source!(Guest);

fn numeric(id: &str) -> Result<&str> {
    if (1..=19).contains(&id.len())
        && !id.starts_with('0')
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        Ok(id)
    } else {
        Err(Fail::Permission)
    }
}

fn film(path: &str) -> Result<&str> {
    numeric(
        path.strip_prefix(MOVIES)
            .and_then(|s| s.strip_suffix(".json"))
            .ok_or(Fail::Permission)?,
    )
}

fn path(id: &str) -> String {
    format!("{API}/{MOVIES}{id}.json")
}

fn rated(fields: &Value) -> bool {
    fields["FSK"].as_array().is_some_and(|values| {
        !values.is_empty()
            && values
                .iter()
                .all(|v| matches!(v.as_str(), Some("0" | "6" | "12" | "16")))
    })
}

fn picture(raw: &str) -> Option<String> {
    let url = if raw.starts_with('/') && !raw.starts_with("//") {
        format!("{API}{raw}")
    } else {
        raw.to_owned()
    };
    (url.strip_prefix(API)?.starts_with('/')
        && !url.contains('?')
        && europe_video::https(&url).is_some())
    .then_some(url)
}

fn restricted(row: &Value) -> bool {
    [
        "private",
        "requiresSubscription",
        "requiresAuth",
        "requiresLogin",
        "premium",
        "isPreview",
        "isTrailer",
        "protected",
    ]
    .into_iter()
    .any(|key| !matches!(row[key], Value::Null | Value::Bool(false)))
}

fn featured(row: &Value) -> Option<String> {
    row["custom_fields"]["featured_img_all"]
        .as_array()?
        .iter()
        .take(16)
        .find_map(|v| picture(v.as_str()?))
}

fn card(row: &Value) -> Option<BookItem> {
    let id = row["id"].as_u64()?.to_string();
    if !rated(&row["custom_fields"]) {
        return None;
    }
    let title = text(row["title"].as_str()?, 256)?;
    Some(BookItem {
        key: path(numeric(&id).ok()?),
        title: title.into(),
        author: None,
        cover_url: row["thumbnail"]
            .as_str()
            .and_then(picture)
            .or_else(|| featured(row)),
    })
}

fn cards(body: &str, home: bool) -> Result<BookPage> {
    let response: Value = decode(body)?;
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    let groups = if home {
        response["homepage_categories"]
            .as_array()
            .ok_or(Fail::InvalidResponse)?
            .as_slice()
    } else {
        std::slice::from_ref(&response)
    };
    // An incomplete shelf must not suppress unrelated films. Check the
    // full projected set before accepting a duplicate with a different FSK.
    let shelves: Vec<_> = groups
        .iter()
        .take(128)
        .filter_map(|group| group["posts"].as_array())
        .collect();
    if !groups.is_empty() && shelves.is_empty() {
        return Err(Fail::InvalidResponse);
    }
    let posts = shelves.iter().flat_map(|shelf| shelf.iter().take(256));
    let denied: BTreeSet<_> = posts
        .clone()
        .filter(|post| {
            let fields = &post["custom_fields"];
            !fields["FSK"].is_null() && !rated(fields)
        })
        .filter_map(|row| row["id"].as_u64())
        .collect();
    for post in posts {
        if post["id"].as_u64().is_some_and(|id| denied.contains(&id)) {
            continue;
        }
        if let Some(book) = card(post)
            && seen.insert(book.key.clone())
        {
            books.push(book);
            if books.len() == 256 {
                break;
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn load(id: &str) -> Result<Value> {
    let url = format!("{}?d=www", path(numeric(id)?));
    let row: Value = decode(&get(&url)?)?;
    if row["id"].as_u64().is_none_or(|v| v.to_string() != id) {
        return Err(Fail::Stale);
    }
    if restricted(&row) || restricted(&row["custom_fields"]) || !rated(&row["custom_fields"]) {
        return Err(Fail::Permission);
    }
    Ok(row)
}

fn safe_slug(slug: &str) -> bool {
    slug.len() <= 256
        && slug.split('/').all(|s| identifier(s) && !s.contains('.'))
        && !slug.split(['/', '-', '_']).any(|part| {
            ["preview", "teaser", "trailer"]
                .iter()
                .any(|w| part.eq_ignore_ascii_case(w))
        })
}

fn files(fields: &Value) -> Result<Vec<&str>> {
    if !rated(fields) {
        return Err(Fail::Permission);
    }
    if fields["drm"] != false {
        return Err(Fail::Unsupported);
    }
    let blank = |v: &Value| v.is_null() || v.as_str().is_some_and(str::is_empty);
    if !blank(&fields["skuSvod"]) || !blank(&fields["skuAvod"]) {
        return Err(Fail::Subscription);
    }
    // We do not infer country from language, fabricate a clock or substitute
    // a different origin when a title depends on a licence decision.
    for field in ["activeCountries", "GEO_Availability_Exclusion"] {
        if fields[field].as_array().is_none_or(|list| !list.is_empty()) {
            return Err(Fail::Region);
        }
    }
    if !blank(&fields["licenseStart"]) || !blank(&fields["licenseEnd"]) {
        return Err(Fail::Unavailable);
    }
    let list = fields["Streaming"].as_array().ok_or(Fail::Unavailable)?;
    let mut seen = BTreeSet::new();
    let items: Vec<_> = list
        .iter()
        .take(128)
        .filter_map(Value::as_str)
        // Normalize only the exact published suffix before performing the
        // same slug, preview and identity checks for every candidate.
        .map(|s| s.strip_suffix(".mp4").unwrap_or(s))
        .filter(|s| safe_slug(s) && seen.insert(*s))
        .take(32)
        .collect();
    if items.is_empty() {
        Err(Fail::Unavailable)
    } else {
        Ok(items)
    }
}

impl Service for Netzkino {
    const VERSION: u32 = 6;
    const ID: &'static str = "org.omnira.de.netzkino";
    const NAME: &'static str = "Netzkino";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Deutsche Filmkategorien und Suche. Nur ausdrücklich frei zugängliche, ungeschützte Filme.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[("home", "Filme")];
    const HOME_FIELDS: &'static [&'static str] = &[
        "homepage_categories.posts.id",
        "homepage_categories.posts.title",
        "homepage_categories.posts.thumbnail",
        "homepage_categories.posts.custom_fields.featured_img_all",
        "homepage_categories.posts.custom_fields.FSK",
    ];
    const ORIGINS: &'static [&'static str] = &[API];
    const PROVIDER: &'static str = "netzkino";
    const RESOLVER: &'static str = API;

    fn browse(_: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        cards(
            &get_projected(
                &format!("{API}/capi-2.0a/index.json?d=www"),
                Self::HOME_FIELDS,
            )?,
            true,
        )
    }

    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        let url = format!("{API}/capi-2.0a/search?q={encoded}&d=www");
        cards(
            &get_projected(
                &url,
                &[
                    "posts.id",
                    "posts.title",
                    "posts.thumbnail",
                    "posts.custom_fields.featured_img_all",
                    "posts.custom_fields.FSK",
                ],
            )?,
            false,
        )
    }

    fn edition(path: &str) -> Result<Edition<'static>> {
        film(path)?;
        Ok(Edition::movie())
    }

    fn details(path: &str) -> Result<BookDetails> {
        let row = load(film(path)?)?;
        let item = card(&row).ok_or(Fail::InvalidResponse)?;
        let director = row["custom_fields"]["Regisseur"]
            .as_array()
            .and_then(|list| list.first())
            .and_then(Value::as_str)
            .and_then(|s| text(s, 160));
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: director.map(str::to_owned),
            cover_url: featured(&row).or(item.cover_url),
            description: row["content"]
                .as_str()
                .and_then(|s| text(s, 16384))
                .map(str::to_owned),
            status: None,
            genres: Vec::new(),
        })
    }

    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let id = film(path)?;
        let data = load(id)?;
        files(&data["custom_fields"])?;
        let row = card(&data).ok_or(Fail::InvalidResponse)?;
        Ok(vec![Programme::single(id, &row.title)])
    }

    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if series {
            return Err(Fail::Permission);
        }
        let data = load(id)?;
        let choices = files(&data["custom_fields"])?;
        for (index, slug) in choices.iter().enumerate() {
            let url = format!("{FILES}/{slug}.mp4");
            let mut identity = DefaultHasher::new();
            identity.write(slug.as_bytes());
            let key = format!("mp4-{id}-{:016x}", identity.finish());
            let mut track = video(&key, "Netzkino MP4", &url, "mp4")?;
            // Streaming publishes distinct files but no quality or language.
            // The ordinal distinguishes the choices, never their stored keys.
            if choices.len() > 1 {
                track.label = format!("Netzkino MP4 · {}", index + 1);
            }
            links.add(track)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filenames_are_bound_to_the_known_delivery_origin() {
        assert!(safe_slug("abc/film-123"));
        for bad in [
            "",
            "//bad",
            "https://file.example/x",
            "../x",
            "a%2Fb",
            "a?b",
            "clip-trailer",
        ] {
            assert!(!safe_slug(bad));
        }
        assert!(film("capi-2.0a/movies/1.json").is_ok());
        assert!(film("capi-2.0a/movies/01.json").is_err());
    }

    #[test]
    fn no_offer_country_age_or_drm_fallback() {
        let item = json!({"Streaming":["one","../two","one","three"],"FSK":["0"],
            "drm":false,"activeCountries":[],"GEO_Availability_Exclusion":[]});
        assert_eq!(
            files(&item).expect("collect distinct public filenames from the unrestricted offer"),
            ["one", "three"]
        );
        for (field, value) in [
            ("skuSvod", json!("subscription")),
            ("FSK", json!(["18"])),
            ("activeCountries", json!(["DE"])),
            ("GEO_Availability_Exclusion", json!(["CH"])),
            ("drm", json!(true)),
            ("licenseStart", json!("2030-01-01")),
        ] {
            let mut denied = item.clone();
            denied[field] = value;
            assert!(files(&denied).is_err());
        }
    }
}
