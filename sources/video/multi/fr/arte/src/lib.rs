// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "fr";
    const ID: &'static str = "org.omnira.fr.arte";
    const DESCRIPTION: &'static str =
        "Films et séries disponibles dans le catalogue public d’ARTE.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Cinéma"),
        ("SER", "Séries"),
        ("HIS", "Histoire"),
        ("SCI", "Sciences"),
        ("CPO", "Culture et pop"),
        ("DEC", "Découverte du monde"),
        ("ACT", "Actualités et société"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
