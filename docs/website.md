# floppaos.pages.dev

The FloppaOS website: one page, no scripts, nothing loaded from other addresses, no tracking. It looks like the
FloppaOS desktop: pure black, the caracal's orange, and the menu is a taskbar at the bottom with the version where
the clock would be.

**Online since 2026-11-22.** Cloudflare Pages project `floppaos`, connected to this repository: every push to
`main` that changes something in `site/` puts this folder online as it is (no build step). Other pushes do not
deploy.

- `_headers`: security headers, stricter than usual (`script-src 'none'`, `style-src 'self'`, `connect-src 'none'`).
- `datenschutz/`: the privacy policy (German, English summary at the end). The footer of every page links it and
  the legal imprint, which is the same one KianFloppa's other sites use (mein.online-impressum.de/kianfloppa/).
  Change the privacy policy when the site starts doing something new with data (scripts, forms, counters,
  another host for downloads).
- The no-warranty notice ("free hobby project, at your own risk, back up first") stands in the
  download section and in "Good to know", with the same wording as the README and the installer's "Before you
  start" page. Keep the three the same.
- `robots.txt`, `sitemap.xml`, `llms.txt`, `404.html`, `.well-known/security.txt` (contact: the shared security page
  floppaland.com/security/), the IndexNow key file (`<32 hex>.txt`).
- `assets/`: styles, the font Bricolage Grotesque (SIL Open Font License, licence file next to it), the logo,
  the link preview picture and a screenshot. The logo and artwork are not under the GPL (`TRADEMARKS.md`).

**2026-12-24:** the menu moved from the bottom to the top. The first screen holds only logo, name, one line, three
buttons and the AMD note (no glow or orange borders, KianFloppa's wish). `changelog/` is the patch notes page, a
page written by `tools/site.py`. Never change versions, patch notes, checksums or download links by hand: they come from
`VERSION`, `news.txt`, `CHANGELOG.md` (dates), `site/iso.json` and `site/dualboot.json`. After changing one of these run
`python3 tools/site.py` and commit; `packages.yml` stops a release when the website is behind. The old start menu
screenshot is off the page (it showed Firefox); a new one from a real FloppaOS PC is still wanted.

Changing the page: keep it free of scripts and of files from other addresses, update `lastmod` in `sitemap.xml`,
bump `?v=` on `site.css` and the font when they change, and check it with `tools/seo_check.py` and
`tools/csp_check.py` from KianFloppa's site repository. When the ISO download is public, the "Download" section
gets the link and the SHA-256 checksum.

## Search engines (2026-12-24)
- Neither floppaos.pages.dev nor floppabrowser.pages.dev was indexed by Google or DuckDuckGo.
- Bing/DuckDuckGo: front pages and changelog/ pages of both sites sent through IndexNow (key file in the site root).
- Google Search Console: sitemap.xml resubmitted for both (still shows "Couldn't fetch"; the files load and parse). "Request indexing" hit the daily quota: request floppaos and floppabrowser front pages again from 2026-12-25.
- The GitHub "Website" field of both repos links to the sites.
- Bing Webmaster Tools (signed in): sitemap.xml and both pages submitted for floppaos and floppabrowser. Front page also submitted for floppamining.com, floppaland.com, notepad, streamchat, files, boost, crosshair, studio, thefinals-data.
- floppashot is not in this Bing account ("unauthorized"); floppamedia and floppataskmanager showed the same kind of error. Still to add.
