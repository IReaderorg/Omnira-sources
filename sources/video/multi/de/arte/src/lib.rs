// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "de";
    const ID: &'static str = "org.omnira.de.arte";
    const DESCRIPTION: &'static str =
        "Filme und Serien aus dem öffentlich verfügbaren ARTE-Katalog.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Filme"),
        ("SER", "Serien"),
        ("HIS", "Geschichte"),
        ("SCI", "Wissenschaft"),
        ("CPO", "Kultur und Pop"),
        ("DEC", "Entdeckung der Welt"),
        ("ACT", "Aktuelles und Gesellschaft"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
