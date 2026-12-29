// SPDX-License-Identifier: Apache-2.0
// Single-author webcomics in the Keiyoushi English registry.
use super::*;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");

pub const RELATED: Option<Related> = None;
pub fn direct() -> Option<LinkHandler> { Some(details) }
pub fn filters() -> Vec<FilterDef> { vec![] }

fn archive() -> Reply<Vec<BookItem>> {
    let url=format!("{BASE}/archive/");
    let mut books=vec![];
    for block in document(&url)?.select(".wp-block-image:has(a)")? {
        let anchor=first(&block,"a")?;
        books.push(BookItem {
            key:link(&url,&anchor.attr("href").ok_or(INVALID)?)?,
            title:format!("{NAME} - {}",anchor.text()),
            author:Some("OSP-Red".into()),
            cover_url:cover(&url,block.select_first("img")?.and_then(|i|i.attr("src"))),
        });
    }
    Ok(books)
}

pub fn browse(_: &str, query:&str, n:u32, _: &[FilterValue]) -> Reply<BookPage> {
    let needle=query.to_lowercase();
    let books=if n==1 {archive()?.into_iter().filter(|b|b.title.to_lowercase().contains(&needle)).collect()} else {vec![]};
    Ok(BookPage {books,has_next_page:false})
}

pub fn details(key:&str) -> Reply<BookDetails> {
    let list=archive()?;
    let completed=list.last().is_some_and(|b|b.key!=key);
    let book=list.into_iter().find(|b|b.key==key).ok_or(DENIED)?;
    Ok(BookDetails {key:book.key,title:book.title,author:book.author,cover_url:book.cover_url,
        description:Some("A fantasy webcomic written and illustrated by Red of Overly Sarcastic Productions.".into()),
        status:completed.then(||"Completed".into()),genres:vec!["fantasy".into()]})
}

fn entries(doc:&Node,base:&str,rows:&mut Vec<ChapterRow>) -> Reply<()> {
    for post in doc.select(".post-content")? {
        let url=link(base,&first(&post,"a.webcomic-link")?.attr("href").ok_or(INVALID)?)?;
        let mut item=chapter(url,first(&post,".post-title a")?.text())?;
        item.number=item.title.split_once('.').and_then(|(_,s)|s.split('-').next()?.parse().ok());
        item.date_upload=post.select_first(".post-date")?.and_then(|n|utilities::date(&n.text()).ok());
        rows.push(item);
    }
    Ok(())
}

pub fn chapters(key:&str) -> Reply<Vec<ChapterRow>> {
    let doc=document(key)?;
    let mut rows=vec![];
    entries(&doc,key,&mut rows)?;
    let pagination=doc.select("#paginav a[title]")?;
    if pagination.len()>8 {return Err(LIMIT.into());}
    for a in pagination.iter().skip(1) {
        let url=link(key,&a.attr("href").ok_or(INVALID)?)?;
        entries(&document(&url)?,&url,&mut rows)?;
    }
    Ok(rows)
}

pub fn pages(key:&str) -> Reply<Vec<String>> {
    images(&document(key)?,key,".webcomic-media .webcomic-link .attachment-full",&["src"])
}
