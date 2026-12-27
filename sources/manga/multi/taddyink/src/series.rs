use super::*;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Series {
    #[serde(rename = "@type")]
    kind: String,
    identifier: String,
    url: String,
    pub(super) name: String,
    creators: Option<Vec<Creator>>,
    description: Option<String>,
    copyright_notice: Option<String>,
    in_language: Option<String>,
    cover_image: Option<Cover>,
    content_rating: String,
    status: Option<String>,
    genres: Option<Vec<String>>,
    pub(super) issues: Vec<Issue>,
}

#[derive(Deserialize)]
struct Cover {
    base_url: String,
    cover_sm: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Issue {
    pub(super) identifier: String,
    pub(super) name: String,
    stories: Option<Vec<Story>>,
    #[serde(rename = "isExclusive")]
    exclusive: Option<bool>,
    #[serde(rename = "isPremium")]
    premium: Option<bool>,
}

#[derive(Deserialize)]
struct Story {
    #[serde(rename = "storyImage")]
    image: Option<Image>,
}

#[derive(Deserialize)]
struct Image {
    base_url: String,
    story: Option<String>,
}

// SSS provides a directory and filename. Preserve both exactly, and never
// follow a provider-supplied origin or derive a substitute filename.
fn asset(origin: &str, base: &str, file: &str, depth: usize) -> Option<String> {
    let path = base
        .strip_prefix(origin)?
        .strip_prefix('/')?
        .strip_suffix('/')?;
    if path.split('/').count() != depth
        || !path.split('/').all(valid_id)
        || file.is_empty()
        || file.len() > 128
        || file.starts_with('.')
        || !file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || !matches!(file.rsplit_once('.')?.1, "jpg" | "jpeg" | "webp" | "png")
    {
        return None;
    }
    Some(format!("{base}{file}"))
}

impl Series {
    pub(super) fn fetch(key: &str) -> Result<Self, String> {
        let id = key
            .strip_prefix(FEED)
            .filter(|id| valid_id(id))
            .ok_or(DENIED)?;
        let mut feed: Series = request(key.into())?;
        feed.validate(id)?;
        Ok(feed)
    }

    pub(super) fn validate(&mut self, id: &str) -> Result<(), String> {
        if self.kind != "ComicSeries"
            || self.identifier != id
            || self.url != format!("{FEED}{id}")
            || self.name.trim().is_empty()
        {
            return Err(INVALID.into());
        }
        if !matches!(
            self.content_rating.as_str(),
            "COMICSERIES_BABY"
                | "COMICSERIES_KIDS"
                | "COMICSERIES_TEENS"
                | "COMICSERIES_MATURE_TEENS"
        ) {
            return Err(DENIED.into());
        }
        // A saved issue key must not resolve to a public duplicate of a
        // withdrawn or premium entry. Check identity before hiding rows.
        let mut ids = BTreeSet::new();
        for issue in &self.issues {
            if valid_id(&issue.identifier) && !ids.insert(issue.identifier.as_str()) {
                return Err(INVALID.into());
            }
        }
        self.issues.retain(|i| {
            i.premium != Some(true)
                && i.exclusive != Some(true)
                && i.stories.as_ref().is_some_and(|s| {
                    !s.is_empty()
                        && s.iter().all(|p| {
                            p.image
                                .as_ref()
                                .and_then(|img| img.story.as_ref())
                                .is_some()
                        })
                })
        });
        for issue in &self.issues {
            if !valid_id(&issue.identifier) || issue.name.trim().is_empty() {
                return Err(INVALID.into());
            }
        }
        // Match the extension's issue order without inventing chapter numbers.
        self.issues.reverse();
        Ok(())
    }

    pub(super) fn issue(&self, id: &str) -> Result<&Issue, String> {
        self.issues
            .iter()
            .find(|i| i.identifier == id)
            .ok_or_else(|| "source.stale".into())
    }

    // Keep descriptive language names in the details. Only a language code
    // already present in the feed is usable as the chapter language.
    pub(super) fn language(&self) -> Option<&str> {
        self.in_language.as_deref().filter(|value| {
            let mut fields = value.split('-');
            let code = fields.next().unwrap_or_default();
            (2..=3).contains(&code.len())
                && code.bytes().all(|c| c.is_ascii_alphabetic())
                && fields.all(|tag| {
                    (2..=4).contains(&tag.len()) && tag.bytes().all(|c| c.is_ascii_alphanumeric())
                })
                && value.len() <= 16
        })
    }

    pub(super) fn details(self) -> BookDetails {
        let cover_url = self
            .cover_image
            .and_then(|c| asset(COVERS, &c.base_url, &c.cover_sm?, 2));
        let text = [self.copyright_notice, self.in_language, self.description]
            .into_iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        BookDetails {
            key: self.url,
            title: self.name,
            cover_url,
            author: author(self.creators),
            description: (!text.is_empty()).then_some(text),
            status: self.status,
            genres: self
                .genres
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.trim_start_matches("COMICSERIES_").replace('_', " "))
                .collect(),
        }
    }
}

impl Issue {
    pub(super) fn pages(&self) -> Result<Vec<String>, String> {
        let stories = self.stories.as_deref().ok_or(DENIED)?;
        if !(1..=512).contains(&stories.len()) {
            return Err("source.limit".into());
        }
        stories
            .iter()
            .map(|p| {
                let img = p.image.as_ref().ok_or(DENIED)?;
                asset(PAGES, &img.base_url, img.story.as_deref().ok_or(DENIED)?, 3)
                    .ok_or_else(|| DENIED.to_owned())
            })
            .collect()
    }
}
