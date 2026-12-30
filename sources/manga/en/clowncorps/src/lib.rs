//! Adapted from Keiyoushi src/en/clowncorps. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/panels.rs"]
mod panels;
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use panels::Panels;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.clowncorps",
    name: "Clown Corps",
    origins: &["https://clowncorps.net"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "Clown Corps by Joe Chouinard. Public archive and optional author notes.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

// A multi-page public archive can exceed the online illustrated index's
// request budget. Preserve the site's own page numbers on the ABI 1 route.
impl Strip for Webcomic {
    const DIRECT: bool = true;
    const NOTES: bool = true;

    fn validate_work(key: &str) -> ResultOf<()> {
        if key == "https://clowncorps.net/comic" {
            Ok(())
        } else {
            Err(DENIED.into())
        }
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        Ok(vec![book(
            &SITE.image("/comic")?,
            SITE.name,
            "Joe Chouinard",
            Some("/wp-content/uploads/2022/11/clowns41.jpg"),
        )?])
    }

    fn entries(work: &str, page: u32) -> ResultOf<Archive> {
        let path = if page == 1 {
            // Keep the work key stable while using the canonical archive.
            "comic/".into()
        } else {
            format!("comic/page/{page}/")
        };
        let doc = document(&path)?;
        let nav = doc
            .select_first("#paginav li.paginav-pages")?
            .ok_or(INVALID)?
            .text();
        let numbers: Vec<u32> = nav
            .split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect();
        let [current, total] = numbers.as_slice() else {
            return Err(INVALID.into());
        };
        if *current != page || page > *total {
            return Err(INVALID.into());
        }
        if *total > 100 {
            return Err(LIMIT.into());
        }
        let mut entries = vec![];
        for row in doc.select(".comic")? {
            let link = row.select_first(".post-title a")?.ok_or(INVALID)?;
            let url = links::absolute(&SITE, &path, &link.attr("href").ok_or(INVALID)?)?;
            let date = row
                .select_first(".post-date")?
                .and_then(|d| time::month_day_year(&d.text()));
            entries.push(chapter(work, Self::direct_path(&url)?, &link.text(), date)?);
        }
        Ok(panels::archive(entries, page < *total))
    }

    fn direct_path(key: &str) -> ResultOf<String> {
        let path = key
            .strip_prefix(SITE.base())
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(DENIED)?;
        let slug = path.strip_prefix("comic/").ok_or(DENIED)?;
        let slug = slug.strip_suffix('/').unwrap_or(slug);
        if slug.is_empty()
            || slug.len() > 180
            || matches!(slug, "page" | "feed" | "embed")
            || !slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(DENIED.into());
        }
        Ok(path.into())
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = document(path)?;
        let mut result = vec![];
        let mut panels = Panels::new(path, &doc)?;
        let include_notes = notes();
        for img in doc.select("#comic img")? {
            if panels.append(&img, &mut result)?
                && include_notes
                && let Some(title) = img.attr("title")
            {
                let words = title.to_ascii_lowercase();
                let fields: Vec<&str> = words.split_whitespace().collect();
                if !matches!(fields.as_slice(),["chapter",a,"page",b] if a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())
                {
                    text(&mut result, &title)?;
                }
            }
        }
        Ok(result)
    }
}
