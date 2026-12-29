// SPDX-License-Identifier: Apache-2.0
// Filter schemas are offline. Retain only public labels when the host supports
// session settings. Always resolve wire values against the current catalog.
type Catalog = Vec<(String, String)>;
const FACETS: &str = "catalog.genre_labels.v1";

fn remember(options: &Catalog) {
    let mut labels = Vec::new();
    for (label, _) in options.iter().take(128) {
        if !label.is_empty() && label.len() <= 80 && !label.contains(['\r','\n']) && !labels.contains(&label) {
            labels.push(label);
        }
    }
    if !labels.is_empty() && let Ok(raw) = serde_json::to_string(&labels) && raw.len() <= 4096 {
        let _ = omnira_source_sdk::host::settings::set(FACETS, &raw);
    }
}

fn catalog_fields(id: &str, label: &str, count: usize) -> Vec<FilterDef> {
    let labels: Vec<String> = omnira_source_sdk::host::settings::get(FACETS)
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if labels.is_empty() {
        return vec![input(id,label)];
    }
    let values: Vec<_> = std::iter::once("-").chain(labels.iter().map(String::as_str)).collect();
    (0..count).map(|i| {
        if i == 0 { choice(id,label,&values) }
        else { choice(&format!("{id}_{i}"), &format!("{label} {}", i+1), &values) }
    }).collect()
}

fn selections(f: &[FilterValue], id: &str) -> Vec<String> {
    let prefix = format!("{id}_");
    f.iter().filter(|v| v.id == id || v.id.starts_with(&prefix))
        .flat_map(|v|v.value.split(',')).map(str::trim)
        .filter(|s| !matches!(*s,""|"-")).map(str::to_owned).collect()
}

fn wire_values(names: &[String], options: &Catalog) -> Reply<Vec<String>> {
    if names.len() > 32 { return Err(LIMIT.into()); }
    let mut selected = vec![];
    for name in names {
        let lower = name.to_lowercase();
        let (_, value) = options.iter().find(|(label, value)| {
            label.to_lowercase() == lower || value == name
        }).ok_or(UNSUPPORTED)?;
        if value.is_empty() || value.len() > 256 { return Err(INVALID.into()); }
        if !selected.contains(value) { selected.push(value.clone()); }
    }
    Ok(selected)
}
