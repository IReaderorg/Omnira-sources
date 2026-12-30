// SPDX-License-Identifier: Apache-2.0
// Matches the three states of FMReader.Genre and NetTruyenS.Genre.
include!("facet_values.rs");

fn genre_state_id(code: &str) -> String {
    format!("facet_{}", code.replace([' ', '+', '-'], "_"))
}

fn tri_fields(defs: &mut Vec<FilterDef>, options: &[(&str, &str)]) {
    for &(label, code) in options {
        defs.push(choice(
            &genre_state_id(code),
            label,
            &["-", "Include", "Exclude"],
        ));
    }
}

fn tri_genres(
    f: &[FilterValue],
    options: &[(&str, &str)],
    positive: &str,
    negative: &str,
) -> Reply<(String, String)> {
    let mut included = saved_choices(f, options, positive)?;
    let mut excluded = saved_choices(f, options, negative)?;
    let mut yes = vec![];
    let mut no = vec![];
    for &(label, code) in options {
        match field(f, &genre_state_id(code)) {
            "" | "-" => (),
            "Include" => {
                included.insert(code);
            }
            "Exclude" => {
                excluded.insert(code);
            }
            _ => return Err(INVALID.into()),
        }
        if label.is_empty() || (included.contains(code) && excluded.contains(code)) {
            return Err(INVALID.into());
        }
        if included.contains(code) {
            yes.push(code);
        }
        if excluded.contains(code) {
            no.push(code);
        }
    }
    Ok((yes.join(","), no.join(",")))
}

#[cfg(test)]
mod genre_state_cases {
    use super::*;
    #[test]
    fn tri_states_merge_saved_values_in_roster_order() {
        let options = [("First", "42"), ("Second", "7"), ("Third", "5")];
        let mut fields = vec![
            FilterValue {
                id: "genres_2".into(),
                value: "Second".into(),
            },
            FilterValue {
                id: "facet_42".into(),
                value: "Include".into(),
            },
            FilterValue {
                id: "facet_5".into(),
                value: "Exclude".into(),
            },
        ];
        assert_eq!(
            tri_genres(&fields, &options, "genres", "notGenres")
                .expect("compatible genre selections"),
            ("42,7".to_owned(), "5".to_owned())
        );
        fields.push(FilterValue {
            id: "notGenres".into(),
            value: "7".into(),
        });
        assert!(tri_genres(&fields, &options, "genres", "notGenres").is_err());
    }
}
