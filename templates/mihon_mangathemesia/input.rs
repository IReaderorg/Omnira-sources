// SPDX-License-Identifier: Apache-2.0
fn input(id: &str, label: &str) -> FilterDef {
    FilterDef::Text { id: id.into(), label: label.into() }
}
