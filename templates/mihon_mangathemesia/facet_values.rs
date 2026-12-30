// SPDX-License-Identifier: Apache-2.0
// Saved slots use either provider labels or wire values. Never send arbitrary text.
fn saved_choices<'a>(
    f: &[FilterValue],
    options: &'a [(&str, &str)],
    id: &str,
) -> Reply<std::collections::BTreeSet<&'a str>> {
    let prefix = format!("{id}_");
    let mut picked = std::collections::BTreeSet::new();
    for entry in f
        .iter()
        .filter(|item| item.id == id || item.id.starts_with(&prefix))
    {
        for token in entry
            .value
            .split(',')
            .map(str::trim)
            .filter(|v| !matches!(*v, "" | "-" | "All"))
        {
            let mut found = options
                .iter()
                .filter(|&&(label, code)| label == token || code == token);
            let &(_, code) = found.next().ok_or(INVALID)?;
            if code.is_empty() || found.any(|&(_, other)| other != code) {
                return Err(INVALID.into());
            }
            picked.insert(code);
        }
    }
    Ok(picked)
}
