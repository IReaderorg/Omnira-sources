# KEEP educational webtoons

Private noncommercial ABI 1 guest for the [environmental education series](https://www.keep.go.kr/contents/netzero_edu/index.html). The guest ID is `org.nextreader.local.keep`. Its only origin is `https://www.keep.go.kr`. This directory has its own Cargo workspace and lock. It has no repository listing or updater.

## Credits and scope

The ten linked records below each identify 환경교육포털 as the source and 2022-02-25 as the registration date. No individual creator is identified in the page credits. Each carries the [KOGL Type 1 attribution license](https://www.kogl.or.kr/info/licenseType1.do). See the portal’s [copyright policy, including section 5](https://www.keep.go.kr/front/helper/copyrightPolicy.html) and [terms of use](https://www.keep.go.kr/front/helper/termsOfUse.html). Use this trial anonymously for educational reading. Retain the title, publisher, date, source page, license and copyright policy with offline copies.

- [환경기념일 연계 웹툰 1. 물](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12602)
- [환경기념일 연계 웹툰 2. 기후변화](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12603)
- [환경기념일 연계 웹툰 3. 생물다양성](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12604)
- [환경기념일 연계 웹툰 4. 지속가능 발전](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12605)
- [환경기념일 연계 웹툰 5. 자원순환](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12606)
- [환경기념일 연계 웹툰 6. 인구증가](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12607)
- [환경기념일 연계 웹툰 7. 대기](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12608)
- [환경기념일 연계 웹툰 8. 생명윤리](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12609)
- [환경기념일 연계 웹툰 9. 자원순환](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12610)
- [환경기념일 연계 웹툰 10. 식량](https://www.keep.go.kr/front/cntnts/cntntsDetailForm.html?cntntsid=12611)

## Access and behavior

Listing, Korean and English keyword search, details and chapter headers use the reviewed catalog. Search terms stay local. No public episode API was identified. Resolving a selected episode makes a single anonymous HTML request without redirects or cookies. It checks the title, credit, date and explicit license again, and reads exactly ten distinct inline image sources in document order. A missing grant or changed chapter stops resolution. No attachment enumeration, account requests or other network origins are used.

The illustrated extension sets vertical reading and enables user-initiated offline copies on verified image tracks. Retrieval addresses belong only to current image requests. Keep them out of diagnostics, snapshots and saved identities. The guest stores no provider responses. Book details carry the source, license and policy links. The first image caption keeps the episode title, publisher, date, license and public content number in one line so the illustrated reader can retain the credit offline. Older hosts can use the ordinary ABI 1 chapter image list.

## Local checks

From this directory, with cached Rust dependencies and an isolated target directory, run

```sh
cargo test --offline --locked -j 1
cargo clippy --offline --locked --all-targets -j 1 -- -D warnings
cargo fmt --check
```

The fixture models parsed credit fields and deliberately unordered synthetic document IDs. Native tests cover the catalog, rights gate, ordering, permissions and identity. The SDK HTML parser runs only in the WASM host. A native pass cannot establish live parsing, rendering or offline behavior. When cleared for a release build, use `cargo build --offline --locked --release --target wasm32-unknown-unknown -j 1` and verify the module separately with a compatible isolated host.
