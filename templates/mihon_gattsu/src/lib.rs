//! Keiyoushi lib-multisrc/gattsu 79b9d048914d, Apache-2.0.
//! Require mature opt-in and the host's per-origin 2s pacing before activation.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    const UNIVERSO: bool;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn original(src: &str) -> String {
    if let Some((file, ext)) = src.rsplit_once('.')
        && let Some((stem, size)) = file.rsplit_once('-')
        && let Some((width, height)) = size.split_once('x')
        && width.parse::<u32>().is_ok()
        && height.parse::<u32>().is_ok()
    {
        return format!("{stem}.{ext}");
    }
    src.into()
}

fn post(site: &Site, key: &str) -> ResultOf<Node> {
    if !site.nsfw || key.starts_with('/') || key.contains(['?', ':']) || key.len() > 220 {
        return Err(DENIED.into());
    }
    safe_path(key)?;
    Node::parse(&get(&format!("{}/{key}", site.base()))?)
}

const OPEN: &str = "a[title='Abrir galeria']";
const INLINE: &str = "div.meio div.post-box ul.post-fotos li a > img, div.meio div.post-box.listaImagens div.galeriaHtml img";

fn gallery(doc: &Node, separate: bool) -> ResultOf<Node> {
    if !separate {
        return doc
            .select_first("div.meio div.post-box")?
            .ok_or_else(|| INVALID.into());
    }
    for item in doc.select("div.meio div.post[itemscope]")? {
        if item.select_first(OPEN)?.is_some() {
            return Ok(item);
        }
    }
    Err(DENIED.into())
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, _: &'a str) -> &'a str {
        "pt-BR"
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let site = self.site();
        if !site.nsfw || page == 0 {
            return Err(DENIED.into());
        }
        let path = match listing {
            "popular" if page == 1 => String::new(),
            "popular" => format!("page/{page}"),
            "search" => format!("page/{page}/?s={}&post_type=post", enc(q)),
            _ => return Err(UNSUPPORTED.into()),
        };
        let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
        let (rows, name, thumb) = if C::UNIVERSO {
            (
                "div.meio div.videos div.video a[href]",
                "span.video-titulo",
                "img.wp-post-image",
            )
        } else {
            (
                "div.meio div.lista ul li a[href]",
                "span.thumb-titulo",
                "span.thumb-imagem img.wp-post-image",
            )
        };
        let mut books = vec![];
        for a in doc.select(rows)? {
            if C::UNIVERSO && a.select_first("span.selo-hd")?.is_some() {
                continue;
            }
            let href = a.attr("href").ok_or(INVALID)?;
            if !href.starts_with(&format!("{}/", site.base())) {
                continue;
            }
            let key = links::path(site, &path, &href)?;
            let title = a.select_first(name)?.ok_or(INVALID)?.text();
            let cover_url = a
                .select_first(thumb)?
                .and_then(|img| links::absolute(site, &path, &img.attr("src")?).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("ul.paginacao li.next > a")?.is_some(),
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let site = self.site();
        let doc = post(site, key)?;
        let item = gallery(&doc, C::UNIVERSO)?;
        let (meta, tags, thumb) = if C::UNIVERSO {
            (
                "ul.paginaPostItens li",
                "Categorias",
                "div.paginaPostThumb > img.wp-post-image",
            )
        } else {
            (
                "ul.post-itens li",
                "Tags",
                "div.post-capa > img.wp-post-image",
            )
        };
        let mut author = None;
        let mut genres = vec![];
        for row in item.select(meta)? {
            if row.text().contains("Artista") {
                author = row.select_first("a")?.map(|n| n.text());
            }
            if row.text().contains(tags) {
                genres.extend(row.select("a")?.iter().map(Node::text));
            }
        }
        let desc = item
            .select("div.post-texto p")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>()
            .join("\n\n")
            .replace("Sinopse :", "");
        Ok(BookDetails {
            key: key.into(),
            title: item.select_first("h1.post-titulo")?.ok_or(INVALID)?.text(),
            author,
            genres,
            status: Some("Completed".into()),
            description: (!desc.trim().is_empty()).then(|| desc.trim().into()),
            cover_url: item
                .select_first(thumb)?
                .and_then(|n| links::absolute(site, key, &original(&n.attr("src")?)).ok()),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = post(self.site(), key)?;
        let item = gallery(&doc, C::UNIVERSO)?;
        if item.select_first("h1.post-titulo")?.is_none()
            || (!C::UNIVERSO && doc.select_first(INLINE)?.is_none())
        {
            return Ok(vec![]);
        }
        Ok(vec![ChapterItem {
            key: chapter_key(key, "single"),
            title: "Capítulo único".into(),
            number: None,
            date_upload: None,
        }])
    }

    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if chapter_key(key, "single") != part {
            return Err(DENIED.into());
        }
        let site = self.site();
        let doc = post(site, key)?;
        let item = gallery(&doc, C::UNIVERSO)?;
        if item.select_first("h1.post-titulo")?.is_none() {
            return Err(DENIED.into());
        }
        let (page, route, selector) = if C::UNIVERSO {
            let raw = item
                .select_first(OPEN)?
                .and_then(|a| a.attr("href"))
                .ok_or(INVALID)?;
            let path = links::path(site, key, &raw)?;
            (
                post(site, &path)?,
                path,
                "div.meio div.galeria div.galeria-foto a img",
            )
        } else {
            (doc, key.to_string(), INLINE)
        };
        page.select(selector)?
            .iter()
            .map(|img| {
                let src = img
                    .attr("data-src")
                    .or_else(|| img.attr("src"))
                    .ok_or(INVALID)?;
                links::absolute(site, &route, &original(&src))
            })
            .collect()
    }
}
