// SPDX-License-Identifier: Apache-2.0
// ABI 1 sends display labels. Only emit the wire values in the provider list.
fn genre_fields(defs: &mut Vec<FilterDef>, options: &[(&str, &str)], id: &str, label: &str, count: usize) {
    let labels: Vec<_> = std::iter::once("-").chain(options.iter().map(|p| p.0)).collect();
    for i in 0..count {
        let field_id = if i == 0 { id.to_owned() } else { format!("{id}_{i}") };
        let caption = if count == 1 { label.to_owned() } else { format!("{label} {}", i+1) };
        defs.push(choice(&field_id, &caption, &labels));
    }
}

fn selected_genres(filters: &[FilterValue], options: &[(&str, &str)], id: &str) -> String {
    let prefix = format!("{id}_");
    let mut selected = Vec::new();
    for item in filters.iter().filter(|v| v.id == id || v.id.starts_with(&prefix)) {
        for label in item.value.split(',').map(str::trim) {
            if let Some(&(_, wire)) = options.iter().find(|&&(name, wire)| label == name || label == wire)
                && !selected.contains(&wire)
            {
                selected.push(wire);
            }
        }
    }
    selected.join(",")
}
