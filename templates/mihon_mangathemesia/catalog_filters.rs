// SPDX-License-Identifier: Apache-2.0
// Filter schemas are offline. Retain only public labels when the host supports
// session settings. Always resolve wire values against the current catalog.
type Catalog = Vec<(String, String)>;
const FACETS: &str = "catalog.genre_labels.v1";

fn displayed(options:&Catalog) -> Vec<String> {
    let mut choices=std::collections::BTreeMap::<String,std::collections::BTreeSet<&str>>::new();
    let names:Vec<_>=options.iter().map(|(name,code)| {
        let label=name.trim().replace(',',"，");
        choices.entry(label.to_lowercase()).or_default().insert(code);
        label
    }).collect();
    names.into_iter().zip(options).map(|(name,(_,value))| {
        if choices.get(&name.to_lowercase()).is_some_and(|ids|ids.len()>1) {
            format!("{name} [{value}]")
        } else {name}
    }).collect()
}

fn remember(options: &Catalog) {
    let mut labels = Vec::new();
    for label in displayed(options).into_iter().take(128) {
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
    let mut fields: Vec<_> = (0..count).map(|i| {
        if i == 0 { choice(id,label,&values) }
        else { choice(&format!("{id}_{i}"), &format!("{label} {}", i+1), &values) }
    }).collect();
    if count > 1 {
        fields.push(input(&format!("{id}_extra"), &format!("{label} · additional names separated by commas")));
    }
    fields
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
    let labels=displayed(options);
    for name in names {
        let lower = name.to_lowercase();
        let mut found=options.iter().zip(&labels).filter_map(|(option,display)| {
            let (label,value)=option;
            (value==name || label.trim().to_lowercase()==lower || display.to_lowercase()==lower).then_some(option)
        });
        let (_,value)=found.next().ok_or(UNSUPPORTED)?;
        if found.any(|(_,candidate)|candidate!=value) {return Err(INVALID.into());}
        if value.is_empty() || value.len() > 256 { return Err(INVALID.into()); }
        if !selected.contains(value) { selected.push(value.clone()); }
    }
    Ok(selected)
}

#[cfg(test)]
mod genre_label_cases {
    use super::*;
    #[test]
    fn duplicate_labels_require_distinct_choices() {
        let source=vec![("Short".into(),"7".into()),("Short".into(),"8".into()),("A, B".into(),"3".into())];
        assert!(wire_values(&["Short".into()],&source).is_err());
        let values = wire_values(&["Short [8]".into(), "A， B".into()], &source)
            .expect("unique displayed genre labels");
        assert_eq!(values, ["8", "3"]);
    }
}
