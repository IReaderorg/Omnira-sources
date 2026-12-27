//! Local noncommercial trial of KEEP's explicitly credited environmental webtoons.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    protocol::*,
    templates::media::Edition,
};

mod detail;
#[cfg(test)]
mod tests;

const SITE: &str = "https://www.keep.go.kr";
const WORK: &str = "contents/netzero_edu/index.html";
const BOOK: &str = "https://www.keep.go.kr/contents/netzero_edu/index.html";
const SERIES: &str = "환경기념일 연계 웹툰";
const PUBLISHER: &str = "환경교육포털";
const DATE: &str = "2022-02-25";
const LICENSE: &str = "https://www.kogl.or.kr/info/licenseType1.do";
const POLICY: &str = "https://www.keep.go.kr/front/helper/copyrightPolicy.html";
const CREDIT: &str = "공공누리 제1유형 (KOGL Type 1)";

struct Episode {
    id: u16,
    number: u8,
    subject: &'static str,
    keyword: &'static str,
}

const fn episode(id: u16, number: u8, subject: &'static str, keyword: &'static str) -> Episode {
    Episode {
        id,
        number,
        subject,
        keyword,
    }
}

// Only pages individually marked Type 1. Never enumerate neighboring record IDs.
const EPISODES: &[Episode] = &[
    episode(12602, 1, "물", "water"),
    episode(12603, 2, "기후변화", "climate change"),
    episode(12604, 3, "생물다양성", "biodiversity"),
    episode(12605, 4, "지속가능 발전", "sustainable development"),
    episode(12606, 5, "자원순환", "resource circulation recycling"),
    episode(12607, 6, "인구증가", "population growth"),
    episode(12608, 7, "대기", "air"),
    episode(12609, 8, "생명윤리", "bioethics"),
    episode(12610, 9, "자원순환", "resource circulation recycling"),
    episode(12611, 10, "식량", "food"),
];

fn edition() -> Edition<'static> {
    Edition {
        language: Some("ko"),
        ..Edition::manhwa()
    }
}

impl Episode {
    fn title(&self) -> String {
        format!("{SERIES} {}. {}", self.number, self.subject)
    }

    fn url(&self) -> String {
        format!(
            "{SITE}/front/cntnts/cntntsDetailForm.html?cntntsid={}",
            self.id
        )
    }

    fn key(&self) -> String {
        format!("episode/{}", self.id)
    }

    fn part(&self, pages: Vec<detail::Picture>) -> Part {
        let segments = pages
            .into_iter()
            .enumerate()
            .map(|(i, picture)| {
                let n = i + 1;
                let mut track = Track::file(
                    &format!("image-{n}"),
                    "image",
                    &format!("{n}쪽"),
                    picture.url,
                );
                // Only Picture values from the verified Type 1 detail page reach this branch.
                track.download = true;
                Segment {
                    alt: Some(picture.alt),
                    ..edition().segment(&format!("page-{n}"), vec![track])
                }
            })
            .collect();
        Part {
            publisher: Some(PUBLISHER.into()),
            number: Some(self.number.to_string()),
            ..edition().part(&self.key(), &self.title(), segments)
        }
    }
}

#[derive(Default)]
struct Keep;
nextreader_source_sdk::export_extended_source!(Keep);

fn check_book(key: &str) -> Result<(), Failure> {
    if key == BOOK {
        Ok(())
    } else {
        Err(Failure::Permission)
    }
}

impl Source for Keep {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.keep".into(),
            name: "KEEP 환경교육 웹툰".into(),
            lang: "ko".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into()],
            supports_latest: false,
            description: format!("비영리 교육용 · {PUBLISHER} · {CREDIT}\n{LICENSE}\n{POLICY}"),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "환경교육 웹툰".into(),
        }]
    }

    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if listing_id != "popular" {
            return Err(Failure::Unsupported.into());
        }
        self.search("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        if page == 0 || query.len() > 512 {
            return Err("source.limit".into());
        }
        let needle = query.trim().to_ascii_lowercase();
        let found = page == 1
            && ([SERIES, PUBLISHER, "keep environmental webtoon manhwa"]
                .iter()
                .any(|s| s.contains(&needle))
                || EPISODES
                    .iter()
                    .any(|e| e.title().contains(&needle) || e.keyword.contains(&needle)));
        Ok(BookPage {
            books: if found {
                vec![BookItem {
                    key: BOOK.into(),
                    title: SERIES.into(),
                    author: Some(PUBLISHER.into()),
                    cover_url: None,
                }]
            } else {
                vec![]
            },
            has_next_page: false,
        })
    }

    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        check_book(book_key)?;
        let sources = EPISODES
            .iter()
            .map(|e| format!("{}\n{}", e.title(), e.url()))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(BookDetails {
            key: BOOK.into(),
            title: SERIES.into(),
            author: Some(PUBLISHER.into()),
            description: Some(format!(
                "환경기념일에 맞춰 물, 기후변화, 식량 등 열 가지 주제를 살펴보는 교육용 웹툰입니다.\n\n출처 · {PUBLISHER} ({DATE})\n{CREDIT} · 출처표시\n{LICENSE}\n저작권정책\n{POLICY}\n\n{sources}"
            )),
            cover_url: None,
            status: None,
            genres: vec!["웹툰".into(), "환경교육".into()],
        })
    }

    fn get_chapters(&self, book_key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        check_book(book_key)?;
        if page == Some(0) {
            return Err("source.limit".into());
        }
        let chapters = EPISODES
            .iter()
            .filter(|_| page.unwrap_or(1) == 1)
            .map(|e| ChapterItem {
                key: e.url(),
                title: e.title(),
                number: Some(e.number.into()),
                date_upload: None,
            })
            .collect();
        Ok(ChapterPage {
            chapters,
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, chapter_key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let selected = EPISODES
            .iter()
            .find(|e| e.url() == chapter_key)
            .ok_or(Failure::Permission)?;
        Ok(detail::read(selected)?
            .into_iter()
            .map(|picture| ChapterPageContent::ImageUrl {
                url: picture.url,
                alt: Some(picture.alt),
            })
            .collect())
    }
}

fn check_request(req: &Request) -> Result<(), Failure> {
    if req.work_key != WORK {
        return Err(Failure::Permission);
    }
    if req.cursor.is_some() || req.asset_key.is_some() {
        return Err(Failure::Unsupported);
    }
    Ok(())
}

impl ExtendedSource for Keep {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ]
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        check_request(req)?;
        if req.part_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let mut work = Work::illustrated_catalog(WORK, edition().work_kind, SERIES);
        work.language = Some("ko".into());
        Ok(work.into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        check_request(req)?;
        let parts = if let Some(key) = &req.part_key {
            let selected = EPISODES
                .iter()
                .find(|e| e.key() == *key)
                .ok_or(Failure::Permission)?;
            vec![selected.part(detail::read(selected)?)]
        } else {
            EPISODES.iter().map(|e| e.part(vec![])).collect()
        };
        Ok(edition().work(WORK, SERIES, parts).into())
    }
}
