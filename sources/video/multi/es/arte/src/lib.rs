// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "es";
    const ID: &'static str = "org.omnira.es.arte";
    const DESCRIPTION: &'static str = "Películas y series del catálogo público de ARTE.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Cine"),
        ("SER", "Series"),
        ("HIS", "Historia"),
        ("SCI", "Ciencia"),
        ("CPO", "Cultura y pop"),
        ("DEC", "Descubrimiento"),
        ("ACT", "Actualidad y sociedad"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
