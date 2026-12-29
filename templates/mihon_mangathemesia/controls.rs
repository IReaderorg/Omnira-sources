// SPDX-License-Identifier: Apache-2.0
fn field<'a>(filters: &'a [FilterValue], id: &str) -> &'a str {
    filters.iter().find(|v| v.id == id).map(|v| v.value.trim()).unwrap_or("")
}

fn choice(id: &str, label: &str, values: &[&str]) -> FilterDef {
    FilterDef::Select {
        id: id.into(), label: label.into(), options: values.iter().map(|s| s.to_string()).collect(),
    }
}
