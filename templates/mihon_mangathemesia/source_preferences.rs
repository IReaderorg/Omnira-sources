// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaThemesiaAlt, MangaBox and MangaK preference keys. The
// installation owns values. No session, grant or mature flag is a preference.
fn preference_schema() -> Option<omnira_source_sdk::preferences::Schema> {
    use omnira_source_sdk::preferences::{Field, Schema};
    let switch = |key: &str, label: &str, default: bool| Field {
        key: key.into(), label: label.into(), kind: "switch".into(),
        defaults: vec![default.to_string()], ..Field::default()
    };
    let items = match SLUG {
        "rokaricomics" | "thunderscans" | "lavascans" => vec![
            switch("pref_auto_random_url", "Look up changing series links in the catalog", true),
        ],
        "mangabat" => vec![switch("pref_force_modern_layout", "Use modern layout", false)],
        "comizy" | "mangabuddy" | "toonilyme" => vec![
            switch("pref_include_tags", "Include tags with genres", false),
            Field {
                key: "pref_blacklist".into(), kind: "text".into(), label: "Excluded genres".into(),
                hint: Some("Separate genre names with commas".into()), limit: Some(256),
                ..Field::default()
            },
        ],
        _ => return None,
    };
    Some(Schema { version: 1, items })
}
