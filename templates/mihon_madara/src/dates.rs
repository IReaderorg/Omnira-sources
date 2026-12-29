//! Normalize site-specific DateTimeFormatter patterns from the Apache-2.0
//! Madara extensions. The host remains responsible for parsing and UTC.
use super::*;

const MONTHS: &[&str] = &[
    "january february march april may june july august september october november december",
    "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
    "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro",
    "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
    "ocak şubat mart nisan mayıs haziran temmuz ağustos eylül ekim kasım aralık",
    "januari februari maret april mei juni juli agustus september oktober november desember",
    "يناير فبراير مارس أبريل مايو يونيو يوليو أغسطس سبتمبر أكتوبر نوفمبر ديسمبر",
    "มกราคม กุมภาพันธ์ มีนาคม เมษายน พฤษภาคม มิถุนายน กรกฎาคม สิงหาคม กันยายน ตุลาคม พฤศจิกายน ธันวาคม",
];

fn month(input: &str, language: &str) -> Option<u32> {
    let local = match language {
        "es" => 1,
        "pt" | "pt-BR" => 2,
        "fr" => 3,
        "tr" => 4,
        "id" => 5,
        "ar" => 6,
        "th" => 7,
        _ => 0,
    };
    if let Some(n) = input.strip_suffix('월') {
        return n.parse().ok();
    }
    let word = input.trim_end_matches('.').to_lowercase();
    for index in [local, 0] {
        if let Some(m) = MONTHS[index]
            .split_whitespace()
            .position(|v| v == word || (word.chars().count() == 3 && v.starts_with(&word)))
        {
            return Some(m as u32 + 1);
        }
    }
    None
}

fn normalize(provider: &str, language: &str, input: &str) -> Option<String> {
    let date = input.trim();
    let mut year;
    let (m, d);
    let numbers: Vec<_> = date.split(['/', '.']).collect();
    if numbers.len() == 3
        && numbers
            .iter()
            .all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
    {
        let a: u32 = numbers[0].parse().ok()?;
        let b: u32 = numbers[1].parse().ok()?;
        let c: u32 = numbers[2].parse().ok()?;
        (year, m, d) = match provider {
            "goodtoon" => (a, b, c),
            "seraphicdeviltry" | "anyonemanga" | "dragontea" | "mangagg" | "rosesquadscans"
            | "topmanhua" | "topmanhuafan" | "hadesnofansub" | "nebulosascan" | "jellycomics" => {
                (c, a, b)
            }
            "allporncomicsco" | "fastestmanga" | "grabberzone" | "allporncomicio" | "lilymanga"
            | "mangareadorg" | "petrotechsociety" | "barmanga" | "taurusfansub"
            | "acervohentai" | "blackparadise" | "cafecomyaoi" | "fleurblanche" | "flowermanga"
            | "hentaitecanet" | "huntersscans" | "minitwoscan" | "portalyaoi" | "tiamanhwa"
            | "yuriverso" | "mangasuper" | "nanomanga" | "averisfansub" | "laviniafansub"
            | "lunascans" | "mangatilkisi" | "ruyamanga" | "sacguzellik" | "tonizutoon"
            | "webtoonhatti" | "mangarama" | "hentaicube" | "hongtrateam" | "quadaocute"
            | "ruahapchanhday" | "truyentuoitho" => (c, b, a),
            _ => return None,
        };
    } else {
        let pieces = date
            .split_whitespace()
            .map(|v| v.trim_end_matches([',', '،']))
            .filter(|&v| v != "de")
            .collect::<Vec<_>>();
        let [a, b, c] = pieces.as_slice() else {
            return None;
        };
        if !matches!(c.len(), 2 | 4) {
            return None;
        }
        year = c.parse::<u32>().ok()?;
        (m, d) = if let Some(m) = month(a, language) {
            (m, b.parse().ok()?)
        } else {
            (month(b, language)?, a.parse().ok()?)
        };
    }
    if year < 100 {
        year += 2000;
    }
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(format!("{year:04}-{m:02}-{d:02}"))
}

pub(super) fn reference(response: &HostHttpResponse) -> Option<String> {
    response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("date"))
        .map(|(_, value)| value.clone())
        .filter(|v| v.len() <= 64)
}

// Day/month fragments in these two indexes run newest to oldest. Anchor
// the first one to the provider's HTTP clock, then account for New Year.
fn calendar(reference: &str) -> Option<(u32, u32, u32)> {
    let mut parts = reference.split_whitespace();
    let _weekday = parts.next()?.strip_suffix(',')?;
    let day = parts.next()?.parse().ok()?;
    let m = month(parts.next()?, "en")?;
    let year = parts.next()?.parse().ok()?;
    Some((year, m, day))
}

fn place_years(dates: &mut [String], reference: &str) {
    let Some(mut newer) = calendar(reference) else {
        return;
    };
    for raw in dates {
        let Some((month, day)) = raw.split_once('/') else {
            continue;
        };
        if month.len() != 2 || day.len() != 2 {
            continue;
        }
        let (Ok(m), Ok(d)) = (month.parse::<u32>(), day.parse::<u32>()) else {
            continue;
        };
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            continue;
        }
        let Some(y) = newer.0.checked_sub(u32::from((m, d) > (newer.1, newer.2))) else {
            break;
        };
        if y < 1900 {
            break;
        }
        newer = (y, m, d);
        *raw = format!("{y:04}-{m:02}-{d:02}");
    }
}

pub(super) fn assign(
    site: &Site,
    rows: &mut [ChapterItem],
    dates: &[String],
    reference: Option<&str>,
) -> ResultOf<()> {
    let mut resolved;
    let dates = if matches!(site.provider(), "manhwadashraw" | "ero18x")
        && let Some(date) = reference
    {
        resolved = dates.to_vec();
        place_years(&mut resolved, date);
        &resolved[..]
    } else {
        dates
    };
    for (chunk, batch) in rows.chunks_mut(100).zip(dates.chunks(100)) {
        if batch.iter().all(String::is_empty) {
            continue;
        }
        let times = utilities::dates(
            &batch.iter().map(String::as_str).collect::<Vec<_>>(),
            reference,
        )?;
        for ((chapter, date), input) in chunk.iter_mut().zip(times).zip(batch) {
            chapter.date_upload =
                if matches!(site.provider(), "hongtrateam" | "quadaocute") && input.len() == 10 {
                    date.and_then(|v| v.checked_sub(7 * 60 * 60 * 1000))
                } else {
                    date
                };
        }
    }
    Ok(())
}

pub(super) fn chapter_date(s: &Site, raw: String) -> String {
    normalize(s.provider(), s.language, &raw).unwrap_or(raw)
}

#[cfg(test)]
mod cases {
    use super::*;
    #[test]
    fn year_boundaries() {
        let mut dates = ["01/03", "12/28", "02/04", "12/11"].map(str::to_owned);
        place_years(&mut dates, "Mon, 06 Jan 2025 08:30:00 GMT");
        assert_eq!(
            dates,
            ["2025-01-03", "2024-12-28", "2024-02-04", "2023-12-11"]
        );
    }

    #[test]
    fn regional_date_order() {
        for (site, lang, date) in [
            ("goodtoon", "ko", "24.04.03"),
            ("manga24", "ko", "4월 3, 2024"),
            ("topmanhuafan", "en", "04/03/2024"),
            ("fastestmanga", "en", "03/04/2024"),
            ("fastestmanga", "tr", "3 Nisan 2024"),
            ("capibaracomic", "es", "3 de abril de 2024"),
        ] {
            assert_eq!(normalize(site, lang, date).as_deref(), Some("2024-04-03"));
        }
    }
}
