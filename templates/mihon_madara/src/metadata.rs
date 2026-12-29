//! Provider metadata rules from Keiyoushi extensions-source@79b9d048914d.
//! CSS in the host has no Jsoup :containsOwn or :matchesOwn. Compare the
//! heading text inside each row so unrelated values are never attributed.
use super::*;

pub(super) fn pair(doc: &Node, label: &str, sibling: &str, wanted: &str) -> ResultOf<Option<Node>> {
    let headings = doc.select(&format!("{label}:has(+ {sibling})"))?;
    let values = doc.select(&format!("{label} + {sibling}"))?;
    if headings.len() != values.len() {
        return Ok(None);
    }
    for (heading, value) in headings.into_iter().zip(values) {
        if heading
            .text()
            .trim()
            .trim_end_matches(':')
            .trim()
            .eq_ignore_ascii_case(wanted)
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

pub(super) fn label_value(
    doc: &Node,
    label: &str,
    sibling: &str,
    wanted: &str,
) -> ResultOf<Option<String>> {
    Ok(pair(doc, label, sibling, wanted)?
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty()))
}

fn matches_label(actual: &str, expected: &str) -> bool {
    actual
        .trim()
        .trim_end_matches(':')
        .trim()
        .eq_ignore_ascii_case(expected)
}

fn append(target: &mut Vec<String>, value: Option<String>) {
    if let Some(v) = value.filter(|s| {
        !s.is_empty() && !matches!(s.as_str(), "Updating" | "Güncelleme" | "Atualizando")
    }) {
        target.push(v);
    }
}

fn normalize(v: &str) -> Option<&'static str> {
    let lower = v.trim().to_lowercase();
    let states: &[(&str, &[&str])] = &[
        (
            "Completed",
            &[
                "completed",
                "completo",
                "completado",
                "concluído",
                "concluido",
                "finalizado",
                "achevé",
                "terminé",
                "hoàn thành",
                "مكتمل",
                "完结",
                "tamamlandı",
                "завершено",
                "tamamlanan",
                "complété",
                "hoàn tất",
                "완결",
                "completa",
            ],
        ),
        (
            "Ongoing",
            &[
                "ongoing",
                "on going",
                "updating",
                "продолжается",
                "em lançamento",
                "em andamento",
                "en cours",
                "ativo",
                "lançando",
                "đang tiến hành",
                "còn nữa",
                "devam ediyor",
                "in corso",
                "in arrivo",
                "مستمر",
                "curso",
                "emision",
                "en marcha",
                "publicandose",
                "publicándose",
                "en emisión",
                "连载中",
                "đang làm",
                "em postagem",
                "devam eden",
                "em progresso",
                "atualizações semanais",
                "виходить",
                "đang ra",
                "đang cập nhật",
                "연재중",
                "en publicación",
                "en publicacion",
                "devam etmekte",
            ],
        ),
        (
            "Hiatus",
            &[
                "on hold",
                "hiatus",
                "pausado",
                "en espera",
                "durduruldu",
                "beklemede",
                "đang chờ",
                "متوقف",
                "en pause",
                "заморожено",
                "en attente",
                "tạm dừng",
                "tạm ngưng",
                "en pausa",
                "em espera",
                "休刊",
                "hiato",
            ],
        ),
        (
            "Cancelled",
            &[
                "canceled",
                "cancelled",
                "cancelado",
                "iptal edildi",
                "đã hủy",
                "ملغي",
                "annulé",
                "cancelada",
                "停刊",
            ],
        ),
        ("Dropped", &["abandonné", "заброшено", "drop"]),
    ];
    states
        .iter()
        .find_map(|&(label, words)| words.iter().any(|&w| lower.contains(w)).then_some(label))
}

fn supplementary(site: &Site, book: &mut BookDetails, people: &mut Vec<String>) -> ResultOf<()> {
    let query = book
        .title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(9)
        .collect::<Vec<_>>()
        .join(" ");
    if query.is_empty() || query.len() > 256 {
        return Ok(());
    }
    let url = format!("{}/?s={}&post_type=wp-manga", site.base, encode(&query));
    for card in site.get(&url)?.select(".c-tabs-item__content")? {
        let Some(href) = attr(&card, ".post-title a", "href")? else {
            continue;
        };
        let Ok(key) = site.series_link(&url, &href) else {
            continue;
        };
        if site.path(&key)? != site.path(&book.key)? {
            continue;
        }
        people.extend(values(
            &card,
            ".mg_author .summary-content a, .mg_artists .summary-content a",
        )?);
        let genres = values(&card, ".mg_genres a")?;
        if !genres.is_empty() {
            book.genres = genres;
        }
        book.status = text(&card, ".mg_status .summary-content")?;
        break;
    }
    Ok(())
}

pub(super) fn finish(
    site: &Site,
    doc: &Node,
    mut book: BookDetails,
    mut people: Vec<String>,
) -> ResultOf<BookDetails> {
    let provider = site.provider();
    let kind = match provider {
        "allporncomic" => text(doc, ".mdr-ci-pill:not([class*=status-])")?,
        "aquamanga" => text(doc, ".aqua-sp-tag")?,
        "battleinfivesecondsaftermeeting" => label_value(doc, "h5", "h4", "Type")?,
        "cocomic" => text(doc, ".asura-hero-badge-type")?,
        "madaradex" => text(doc, ".mdxr-type-badge")?,
        "dragontranslationorg" => text(doc, "h1 span")?,
        "mabrute" => text(doc, ".mo2-hd-type")?,
        "hentaitecanet" => label_value(doc, ".summary-heading", ".summary-content", "Tipo")?,
        "mindafansub" | "nonafansub" => {
            label_value(doc, ".summary-heading", ".summary-content", "Tür")?
        }
        "turkcemanga" => label_value(doc, ".summary-heading", ".summary-content", "Tip")?,
        "webtoonscan" | "nhentaiyaoi" | "merlinmanga" => None,
        _ if site.id == "org.omnira.es.manhwaonline" => {
            label_value(doc, ".summary-heading", "div", "Tipo")?
        }
        _ => label_value(doc, ".summary-heading", ".summary-content", "Type")?,
    };
    append(
        &mut book.genres,
        kind.filter(|v| provider != "fastestmanga" || v.chars().any(char::is_alphabetic)),
    );
    let mut prefix = None;
    let mut suffix = None;
    let status_label = match provider {
        "toonfr" => "Statut",
        "nocturnesummer" => "Estado",
        "manhwalatino" => "Estado del comic",
        "turkcemangaoku" => "Durumu",
        "tonizutoon" => "Durum",
        "hongtrateam" => "Tình trạng",
        "quadaocute" => "Trạng thái",
        "hentaicube" => "Tình trạng",
        "setsuscans" | "hadesnofansub" | "acervohentai" | "euphoriascan" | "fleurblanche"
        | "mangasuper" | "zazamanga" | "hentaitecanet" | "manhwadashraw" => "Status",
        _ => "",
    };
    if !status_label.is_empty() {
        let value = label_value(doc, ".summary-heading", "div", status_label)?;
        if value.is_some() {
            book.status = value;
        }
    }
    if matches!(
        provider,
        "hongtrateam"
            | "quadaocute"
            | "covenscan"
            | "tonizutoon"
            | "nonafansub"
            | "manhwalatino"
            | "mangahot"
            | "webtoonscan"
            | "hentaitecanet"
            | "nhentaiyaoi"
    ) {
        for row in doc.select(".post-content_item")? {
            let Some(label) = text(&row, ".summary-heading, h5")? else {
                continue;
            };
            let label = label.trim().trim_end_matches(':').trim();
            match (provider, label) {
                ("hongtrateam", "Tác giả" | "Họa sĩ")
                | ("covenscan", "Author")
                | ("tonizutoon", "Yazar") => append(&mut people, text(&row, ".summary-content")?),
                ("quadaocute", "Tác giả") => people.extend(values(&row, ".author-content a")?),
                ("quadaocute", "Họa sĩ") => people.extend(values(&row, ".artist-content a")?),
                ("nonafansub", "Yıl") => prefix = text(&row, ".summary-content")?,
                ("manhwalatino", "Resumen") => {
                    book.description = paragraph(&row, "div.summary-container")?
                }
                ("webtoonscan" | "mangahot", "Type") => {
                    suffix = text(&row, ".summary-content")?;
                    if provider == "webtoonscan" {
                        book.genres.retain(|v| Some(v) != suffix.as_ref());
                    }
                }
                ("nhentaiyaoi", "Language") => {
                    book.genres.extend(values(&row, ".summary-content a")?)
                }
                _ if matches_label(label, status_label) && !status_label.is_empty() => {
                    if let Some(v) = text(&row, ".summary-content")? {
                        book.status = Some(v);
                    }
                }
                _ => {}
            }
        }
    }
    match provider {
        "anyonemanga" => {
            for row in doc.select(".am-manga-meta tr")? {
                let Some(label) = text(&row, "td")? else {
                    continue;
                };
                match label.trim_end_matches(':').trim() {
                    "Author(s)" | "Artist(s)" => people.extend(values(&row, "td:nth-child(2) a")?),
                    "Status" => book.status = text(&row, "td:nth-child(2)")?,
                    "Type" => append(&mut book.genres, text(&row, "td:nth-child(2)")?),
                    _ => {}
                }
            }
        }
        "inkapk" => {
            for who in ["Autor", "Arte"] {
                append(&mut people, label_value(doc, ".lbl", "span", who)?);
            }
            book.status = label_value(doc, ".lbl", "span", "Status")?;
        }
        "allporncomic" => {
            for (label, list) in [("Genre", &mut book.genres), ("Artist", &mut people)] {
                if let Some(row) = pair(doc, ".mdr-ci-details dt", "dd", label)? {
                    list.extend(values(&row, "a")?);
                }
            }
        }
        "manhwatoon" => {
            book.status = label_value(doc, ".mt-information dt", "dd", "Status")?;
            append(
                &mut book.genres,
                label_value(doc, ".mt-information dt", "dd", "Type")?,
            );
        }
        "dragontranslationorg" => book.status = label_value(doc, "span", "span", "Estado")?,
        "manhuausunoriginal" => book.status = label_value(doc, ".l", ".v", "Status")?,
        "mabrute" => {
            for row in doc.select(".mo2-hd-chip")? {
                if matches!(
                    text(&row, ".mo2-hd-chip-label")?.as_deref(),
                    Some("Auteur" | "Artiste")
                ) {
                    append(&mut people, text(&row, "strong")?);
                }
            }
        }
        "cocomic" => {
            for row in doc.select(".asura-chip")? {
                if text(&row, ".chip-label")?.is_some_and(|v| v.contains("Artist")) {
                    append(&mut people, text(&row, ".chip-val")?);
                }
            }
            people.retain(|v| v != "TBA");
        }
        "sacguzellik" | "mangatilkisi" => {
            for row in doc.select(".mgcr-modern-card__fact")? {
                let label = row.text();
                if label.contains("Durum") {
                    book.status = text(&row, "strong")?;
                } else if label.contains("Yayın Tarihi") {
                    prefix = text(&row, "strong")?;
                } else if label.contains("Tür") {
                    append(&mut book.genres, text(&row, "strong")?);
                }
            }
        }
        "frierenonline" | "battleinfivesecondsaftermeeting" => {
            for label in ["Author", "Artist"] {
                if let Some(row) = pair(doc, "h5", "h4", label)? {
                    if provider == "frierenonline" {
                        append(&mut people, Some(row.text()));
                    } else {
                        people.extend(values(&row, "a")?);
                    }
                }
            }
            book.status = label_value(doc, "h5", "h4", "Status")?;
            if let Some(row) = pair(doc, "h5", "h4", "Tag")? {
                book.genres.extend(values(&row, "a")?);
            }
        }
        "merlinmanga" => {
            book.genres = values(doc, "div.genres-content a")?;
            people.retain(|v| v != "Güncelleme");
        }
        "kensscan" => supplementary(site, &mut book, &mut people)?,
        "topcomicporno" | "topcomicpornonet" => {
            if provider == "topcomicporno" {
                if let Some(names) = text(doc, "header.mq-series-heading p.mq-eyebrow")? {
                    book.genres.extend(
                        names
                            .split(',')
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .map(str::to_owned),
                    );
                }
            } else {
                book.genres
                    .extend(values(doc, "header.mq-series-heading .mq-series-genres a")?);
            }
            if let Some(raw) = book.description.take() {
                let paragraphs = raw
                    .split("\n\n")
                    .filter(|p| {
                        let lower = p.to_lowercase();
                        !["topcomicporno", "manhwas.es", "telegram"]
                            .iter()
                            .any(|ad| lower.contains(*ad))
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                book.description = (!paragraphs.is_empty()).then_some(paragraphs);
            }
        }
        "zazamanga" => {
            if values(doc, "div.summary__content h2")?
                .iter()
                .any(|v| v.contains("Highlights"))
            {
                let lines = values(doc, "div.summary__content h2 ~ p")?;
                book.description = (!lines.is_empty()).then(|| lines.join("\n\n"));
            }
        }
        "hentaitecanet" => {
            let mut lines = values(doc, ".summary__content > h3 ~ *")?;
            if lines.is_empty() {
                lines = values(doc, ".summary__content > *")?;
            }
            if !lines.is_empty() {
                book.description = Some(lines.join("\n\n"));
            }
        }
        "topmanhuafan" => {
            let title = book.title.as_str();
            let a = format!("Read manga {title}");
            let b = format!("Read {title} Manhua");
            let raw = book.description.take().unwrap_or_default();
            let clean = raw
                .lines()
                .map(str::trim)
                .filter(|&line| line != a && line != b && line != title)
                .collect::<Vec<_>>()
                .join("\n");
            book.description = (!clean.trim().is_empty()).then(|| clean.trim().to_string());
        }
        _ => {}
    }
    if let Some(state) = &book.status
        && let Some(v) = normalize(state)
    {
        book.status = Some(v.into());
    }
    let mut seen = std::collections::BTreeSet::new();
    book.genres.retain(|v| seen.insert(v.to_lowercase()));
    seen.clear();
    people.retain(|v| seen.insert(v.to_lowercase()));
    book.author = (!people.is_empty()).then(|| people.join(", "));
    if prefix.is_some() || suffix.is_some() {
        book.description = Some(
            [prefix, book.description.take(), suffix]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n\n"),
        );
    }
    Ok(book)
}
