//! Adapted from Keiyoushi src/en/theinterpretationofshadows. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.theinterpretationofshadows",
    name: "The Interpretation of Shadows",
    origins: &["https://tioscomic.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "The Interpretation of Shadows by nyoomian. Public English chapters.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

use omnira_source_sdk::host::http;
const WORK: &str = "shadows";

// A reader may finish verification in the app. Only the host sees and scopes
// cookies. Never run page scripts, request a token or retry from the guest.
fn approved(path: &str) -> ResultOf<HostHttpResponse> {
    let mut request = HostHttpRequest::get(SITE.image(&format!("/{path}"))?);
    request.allow_redirects = false;
    request.use_cookies = true;
    let response = http::request(&request)?;
    if response.final_url != request.url {
        return Err(DENIED.into());
    }
    if response.body.len() > 2 * 1024 * 1024 {
        return Err(LIMIT.into());
    }
    if response.body.contains("<title>One moment, please...")
        || (response.status == 415
            && response
                .headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("server") && v.starts_with("openresty")))
    {
        return Err("source.verification".into());
    }
    match response.status {
        200 => Ok(response),
        401 => Err("source.authentication".into()),
        300..=399 | 403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

impl Strip for Webcomic {
    fn validate_work(key: &str) -> ResultOf<()> {
        if key == WORK {
            Ok(())
        } else {
            Err(DENIED.into())
        }
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        Ok(vec![book(
            WORK,
            SITE.name,
            "nyoomian",
            Some("/wp-content/uploads/2023/10/cropped-TIOS_Cover_Thumbnail-1.jpg"),
        )?])
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let mut entries = vec![];
        // Leave the fourth request available for the selected episode.
        for n in 1..=3 {
            let route = format!(
                "wp-json/wp/v2/comic?per_page=100&page={n}&_fields=date_gmt%2Clink%2Ctitle"
            );
            let response = approved(&route)?;
            let posts: Vec<serde_json::Value> =
                serde_json::from_str(&response.body).map_err(|_| INVALID)?;
            if posts.len() > 100 {
                return Err(LIMIT.into());
            }
            for post in &posts {
                let link = post["link"].as_str().ok_or(INVALID)?;
                // Upstream uses encodedPath. Discard decoration rather than
                // persisting query values or fragments in chapter keys.
                let route = link.split(['?', '#']).next().ok_or(INVALID)?;
                let path = links::path(&SITE, "", route)?;
                if !path.starts_with("archives/comic/") || path == "archives/comic/" {
                    return Err(DENIED.into());
                }
                let title = post["title"]["rendered"].as_str().ok_or(INVALID)?;
                let display = Node::parse(&format!("<p>{title}</p>"))?.text();
                let date = post["date_gmt"]
                    .as_str()
                    .and_then(|v| time::timestamp(&format!("{v}Z")));
                entries.push(chapter(work, path, &display, date)?);
            }
            let last = response
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("x-wp-totalpages"))
                .and_then(|(_, v)| v.parse::<usize>().ok());
            if last.is_some_and(|limit| limit < n)
                || (last.is_some_and(|limit| limit > n) && posts.len() < 100)
            {
                return Err(INVALID.into());
            }
            if posts.len() < 100 || last == Some(n) {
                entries.reverse();
                for (index, row) in entries.iter_mut().enumerate() {
                    row.item.number = Some((index + 1) as f32);
                }
                return Ok(Archive {
                    entries,
                    more: false,
                });
            }
        }
        Err(LIMIT.into())
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        Node::parse(&approved(path)?.body)?
            .select("#comic .default-lang img")?
            .iter()
            .map(|img| image(path, img))
            .collect()
    }
}
