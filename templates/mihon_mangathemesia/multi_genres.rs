// SPDX-License-Identifier: Apache-2.0
// MangaReader and MangaWork expose checkboxes. Preserve earlier numbered slots on input.
include!("facet_values.rs");

fn option_key(id: &str, code: &str) -> String {
    format!("facet_{}_{code}", id.trim_end_matches("[]"))
}

fn multi_fields(defs: &mut Vec<FilterDef>, options: &[(&str, &str)], id: &str, label: &str) {
    if options.len() <= 55 {
        for &(name, code) in options.iter().filter(|(_, code)| !code.is_empty()) {
            defs.push(FilterDef::Toggle {
                id: option_key(id, code),
                label: format!("{label} · {name}"),
                default: false,
            });
        }
    } else {
        // The large Portuguese roster and year list together exceed the ABI input bound.
        let labels: Vec<_> = std::iter::once("-")
            .chain(options.iter().filter(|v| !v.1.is_empty()).map(|v| v.0))
            .collect();
        for n in 0..4 {
            let key = if n == 0 {
                id.to_string()
            } else {
                format!("{id}_{n}")
            };
            defs.push(choice(&key, &format!("{label} {}", n + 1), &labels));
        }
        defs.push(FilterDef::Text {
            id: format!("{id}_extra"),
            label: format!("{label} · outros separados por vírgulas"),
        });
    }
}

fn multi_values<'a>(
    f: &[FilterValue],
    options: &'a [(&str, &str)],
    id: &str,
) -> Reply<Vec<&'a str>> {
    let mut selected = saved_choices(f, options, id)?;
    let mut values = vec![];
    for &(_, code) in options {
        if code.is_empty() {
            continue;
        }
        if field(f, &option_key(id, code)) == "true" {
            selected.insert(code);
        }
        if selected.remove(code) {
            values.push(code);
        }
    }
    Ok(values)
}

#[cfg(test)]
mod multi_selection_cases {
    use super::*;
    #[test]
    fn repeated_filters_keep_provider_order() {
        let options = [("All", ""), ("First", "5"), ("Second", "2")];
        let mut fields = vec![
            FilterValue {
                id: "genre[]_1".into(),
                value: "Second".into(),
            },
            FilterValue {
                id: "facet_genre_5".into(),
                value: "true".into(),
            },
        ];
        assert_eq!(
            multi_values(&fields, &options, "genre[]").expect("valid checkbox and saved genre"),
            ["5", "2"]
        );
        fields.push(FilterValue {
            id: "genre[]_extra".into(),
            value: "Missing".into(),
        });
        assert!(multi_values(&fields, &options, "genre[]").is_err());
    }
}
