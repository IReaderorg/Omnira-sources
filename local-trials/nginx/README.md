# Nginx operator library

Private ABI 1 trial. No default server, media, account or access grant.
Use only with an operator-approved public HTTPS catalog of authorized movies
and series. A private LAN, an authenticated library and signed links are
unsupported. No permission to redistribute, cast or download is requested.

## Configure one operator before building

In the operator's own copy of source.toml append a dot and a unique, stable
lowercase alphanumeric operator identifier (1–40 characters) to the source ID.
Set origins to a one-element array containing the approved lowercase HTTPS
origin without path, port, user information or trailing slash. Keep the two
single-line fields in their existing JSON-compatible literal form. The guest
embeds this file at compile time. Missing configuration leaves access disabled.
Use a fresh ID for an unrelated library. The host must separately approve the
exact origin. Guest runtime preferences cannot grant origins and are absent
during anonymous playback resolution.

## Directory contract

Use a dedicated origin with standard nginx HTML autoindex pages at /Movies/
and /Series/. List only approved titles in those two directories. Only direct
relative child hrefs are eligible. Names accept ASCII letters, digits,
hyphens, underscores, periods, parentheses and tildes, with spaces and UTF-8
encoded as percent escapes. No redirects, cookies or query strings.
Directory pages are limited to 512 KiB and 4,096 anchors each.

- Each movie directory has one NFO and a matching media stem.
- Series directories contain tvshow.nfo and Season N directories with
  positive numbers. Each episode has a same-stem NFO and a distinct S01E02
  style word in its filename. The filename supplies the episode label.
- Use a matching stem plus .mp4, .m4v or .webm, optionally with a quality
  suffix such as .720p before the extension. Use byte-range capable files.
  Same-stem .vtt or .srt captions can have a language suffix such as .en.
  Use lowercase extensions. Keep one unambiguous stem per episode.
- Details read title, plot and genre from the listed NFO and use poster.jpg
  only when listed. Browsing and search use folder names, 40 results per
  page. The guest never scans every title's metadata to search.

The offline content response advertises an online playback index. Only the
approved index lookup returns direct tracks. It rechecks membership and
reads two seasons per page, up to eight seasons and 256 episodes per page.
Host aggregate caps still apply (512 parts, 1,024 video choices, 4 MiB).
No episode NFO fan-out, third-party extractor, media fetch by the guest,
or implicit playback. No catalog size or working playback is claimed.
