//! Apache-2.0, Keiyoushi src/es/lectorxd and src/es/zonatmoorgunoriginal at 79b9d048914d.
use super::*;
fn raw(v: &Value) -> &Value {
    if v.as_array()
        .is_some_and(|a| a.len() == 2 && (a[0].is_number() || a[0].is_string()))
    {
        &v[1]
    } else {
        v
    }
}
pub(super) fn parts(path: &str, doc: &Node) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut seen = BTreeSet::new();
    let [selector, link, name, date] = CONFIG.chapters;
    if MODULE == "lectorxd" {
        let data: Value =
            serde_json::from_str(&attr(doc, selector, link)?.ok_or(BAD)?).map_err(|_| BAD)?;
        let kind = clean(required(raw(&data["mangaType"]))?)?;
        let slug = clean(required(raw(&data["mangaSlug"]))?)?;
        if lectorxd::series(path)? != (kind, slug) {
            return Err(DENIED.into());
        }
        for record in array(raw(&data["chapters"]))? {
            let row = raw(record);
            if [
                "locked",
                "isLocked",
                "premium",
                "isPremium",
                "requiresLogin",
            ]
            .iter()
            .any(|key| raw(&row[*key]) == true)
            {
                continue;
            }
            let number = scalar(raw(&row[name]))?;
            let mut id = format!("{kind}/{slug}/leer/{}", clean(&number)?);
            if let Some(group) = string(raw(&row["groupId"])) {
                parameter(&mut id, "g", decimal(&group)?);
            }
            if !seen.insert(id.clone()) {
                continue;
            }
            chapters.push(chapter(
                path,
                &id,
                &format!("Capítulo {number}"),
                number.parse().ok(),
            )?);
            dates.push(string(raw(&row[date])).unwrap_or_default());
        }
    } else {
        for row in doc.select(selector)? {
            if !shown(&row)? {
                continue;
            }
            let number = need(&row, name)?;
            let mut groups = std::collections::BTreeMap::new();
            let mut unavailable = BTreeSet::new();
            for entry in row.select(".chapter-detail:has(> a[href*='/view_uploads/']), .chapter-detail *:has(> a[href*='/view_uploads/'])")? {
                let uploads=entry.select("a[href*='/view_uploads/']")?;
                if uploads.len()!=1 {continue;}
                let href=need(&uploads[0],"@href")?;
                if !shown(&entry)? {unavailable.insert(href);continue;}
                let names=terms(&entry,"a[href*='/groups/']")?;
                if names.len()==1 {groups.insert(href,names[0].clone());}
            }
            let stamp = field(&row, date)?
                .and_then(|v| {
                    let mut parts = v.split_whitespace().last()?.split('/');
                    let (d, m, y) = (parts.next()?, parts.next()?, parts.next()?);
                    if parts.next().is_some() || y.len() != 4 || d.len() != 2 || m.len() != 2 {
                        return None;
                    }
                    Some(format!("{y}-{m}-{d}"))
                })
                .unwrap_or_default();
            for item in row.select(link)? {
                if !shown(&item)? {
                    continue;
                }
                let href = need(&item, "@href")?;
                if unavailable.contains(&href) {
                    continue;
                }
                let id = reference(SITE, &href)?;
                if !seen.insert(id.clone()) {
                    continue;
                }
                let mut label = format!("Capítulo {number}");
                if let Some(group) = groups.get(&href) {
                    label.push_str(&format!(" ({group})"));
                }
                chapters.push(chapter(path, &id, &label, number.parse().ok())?);
                dates.push(stamp.clone());
            }
        }
    }
    times(&mut chapters, &dates, None)?;
    chapters.reverse();
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
