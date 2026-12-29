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
        _ if LANG=="multi" => {
            let (_, options)=language_field()?;
            let default=options.first()?.clone();
            let choices=options.into_iter().map(|label|omnira_source_sdk::preferences::Choice {
                key:label.clone(), label
            }).collect();
            vec![Field { key:"catalog_language".into(), kind:"language".into(),
                label:"Default catalog language".into(), choices, defaults:vec![default], ..Field::default() }]
        }
        _ => return None,
    };
    Some(Schema { version: 1, items })
}

// Grouped registrations already own their exact upstream language list.
// Preserve explicit filters and the saved language in an existing series URL.
fn language_field() -> Option<(String,Vec<String>)> {
    if LANG!="multi" {return None;}
    family::filters().into_iter().find_map(|field| match field {
        FilterDef::Select {id,options,..} if matches!(id.as_str(),"language"|"lang") && options.len()>1 =>Some((id,options)),
        _=>None,
    })
}

fn preferred_language() -> Option<FilterValue> {
    if LANG!="multi" {return None;}
    let value=omnira_source_sdk::host::settings::get("catalog_language")?;
    let (id,options)=language_field()?;
    options.contains(&value).then_some(FilterValue {id,value})
}
