#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes every version, checksum, download link and patch note on the website, so that they can't contradict each other.

  site.py           bring site/, README.md and docs/install-guide.md up to date (then commit)
  site.py --check   change nothing, stop with an error if something is out of date (runs before every release of packages)

Sources, and nothing else:
  VERSION                               the newest version
  packages/floppaos-common/news.txt     the patch notes, the same lines that Update FloppaOS shows
  CHANGELOG.md                          only the date of each version
  site/iso.json                         the ISO on offer: version, tag (its name in links), size, sha256
  site/dualboot.json                    the Windows app on offer: version, sha256 (the app updates itself from it)

In index.html, llms.txt and README.md the text between <!--gen NAME--> and <!--/gen--> is written by this script.
"""
import hashlib
import html
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
MONTHS = "January February March April May June July August September October November December".split()


def releases():
    """[(version, date, [lines])], newest first"""
    log = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    dates = dict(re.findall(r"^## (\d+\.\d+\.\d+)(?:-\w+)? \((\d{4}-\d\d-\d\d)", log, re.M))
    found = []
    for line in (ROOT / "packages/floppaos-common/news.txt").read_text(encoding="utf-8").splitlines():
        if re.fullmatch(r"\d+\.\d+\.\d+", line):
            found.append((line, dates.get(line), []))
        elif line and not line.startswith("#"):
            found[-1][2].append(line)
    return found


def day(date):
    y, m, d = date.split("-")
    return f"{int(d)} {MONTHS[int(m) - 1]} {y}"


def item(line):
    """A line of the news as HTML, with the app's name before the colon in bold"""
    m = re.fullmatch(r"([A-Z][\w .']{2,28}): (.+)", line)
    return f"<li><b>{html.escape(m[1])}:</b> {html.escape(m[2][0].upper() + m[2][1:])}</li>" if m else f"<li>{html.escape(line)}</li>"


def fill(text, name, new):
    """Replaces what stands between the marks of this name; every mark has to exist."""
    text, n = re.subn(rf"(<!--gen {name}-->).*?(<!--/gen-->)", lambda m: m[1] + new + m[2], text, flags=re.S)
    if not n:
        raise SystemExit(f"The mark <!--gen {name}--> is missing")
    return text


def build():
    news = releases()
    newest = news[0]
    version = (ROOT / "VERSION").read_text().strip()
    if version != newest[0]:
        raise SystemExit(f"VERSION says {version}, but the newest entry in news.txt is {newest[0]}")
    missing = [v for v, date, _ in news if not date]
    if missing:
        raise SystemExit(f"CHANGELOG.md has no date for {', '.join(missing)}")
    iso, app = json.loads((SITE / "iso.json").read_text()), json.loads((SITE / "dualboot.json").read_text())
    file = f"floppaos-{iso['tag']}-x86_64.iso"
    repo = "https://github.com/KianFloppa/floppaos"
    month = "{1} {2}".format(*day(dict((v, d) for v, d, _ in news)[iso["version"]]).split())
    behind = "" if iso["version"] == version else f" Update FloppaOS brings it to {version} after the installation."
    css = hashlib.sha256((SITE / "assets/site.css").read_bytes()).hexdigest()[:8]
    out = {}

    menu = lambda home: f'''<nav class="taskbar" aria-label="Sections">
  <a class="start" href="{home}#top"><img src="/assets/logo.svg" alt="FloppaOS, back to the top" width="28" height="28"></a>
  <a href="{home}#features">Features</a>
  <a href="{home}#try">Try it</a>
  <a href="{home}#download">Download</a>
  <a href="/changelog/"{'' if home != '/' else ' aria-current="page"'}>Patch notes</a>
  <a href="{repo}">Source</a>
  <a class="version" href="/changelog/#v{version}" title="Newest version: what is new"><span>Version&nbsp;</span>{version}</a>
</nav>'''

    # ---- front page ----
    page = (SITE / "index.html").read_text(encoding="utf-8")
    page = re.sub(r"site\.css\?v=\w+", f"site.css?v={css}", page)
    page = fill(page, "menu", "\n" + menu("") + "\n")
    page = fill(page, "newest", f'Newest version: <a href="/changelog/#v{version}">{version}</a>, {day(newest[1])}')
    page = fill(page, "news", "<ul>" + "".join(item(l) for l in newest[2][:5]) + f'</ul><a href="/changelog/">All patch notes</a>')
    page = fill(page, "app", f'<a class="button primary" href="{app["url"].removeprefix("https://floppaos.pages.dev")}" download>Install from Windows</a>')
    page = fill(page, "app2", f'<a class="button primary" href="{app["url"].removeprefix("https://floppaos.pages.dev")}" download>Download FloppaOS Dual Boot for Windows</a>')
    page = fill(page, "appsum", app["sha256"])
    page = fill(page, "iso", f'''
    <p>Version {iso["version"]}, {month}.{behind} What is in it: <a href="{repo}/releases/tag/v{iso["tag"]}">release notes</a>.</p>
    <p class="actions"><a class="button" href="/download/{file}" download>Download the ISO ({iso["size"]})</a></p>
    <p>Check the download: its <span class="nowrap">SHA-256</span> checksum must be<br><code class="sum">{iso["sha256"]}</code><br>On Windows type <code>Get-FileHash {file}</code> in PowerShell, on Linux <code>sha256sum {file}</code>.</p>
    ''')
    page = fill(page, "sources", f'<a href="{repo}/releases/tag/sources-{iso["tag"]}">source release</a>')
    out[SITE / "index.html"] = page

    # ---- patch notes: the whole page ----
    head = page[:page.index("<body")]
    title, about = "FloppaOS patch notes", f"What is new in FloppaOS {version} and every version before it."
    head = re.sub(r"<title>.*?</title>", f"<title>{title}</title>", head)
    head = re.sub(r'(<meta (?:name="description"|property="og:description") content=")[^"]*', lambda m: m[1] + about, head)
    head = re.sub(r'(<meta property="og:title" content=")[^"]*', lambda m: m[1] + title, head)
    head = re.sub(r'((?:rel="canonical" href|property="og:url" content)="https://floppaos\.pages\.dev/)"', r'\1changelog/"', head)
    head = re.sub(r'<script type="application/ld\+json">.*?</script>\n', "", head, flags=re.S)
    notes = "\n".join(f'''  <section id="v{v}">
    <h2>{v}{' <span class="new">Newest</span>' if v == version else ''}</h2>
    <p class="date">{day(date)}</p>
    <ul>{"".join(item(l) for l in lines)}</ul>
  </section>''' for v, date, lines in news)
    out[SITE / "changelog/index.html"] = f'''{head}<body id="top">
<!-- Written by tools/site.py from packages/floppaos-common/news.txt. Do not change it here. -->
<a class="skip" href="#main">Skip to content</a>
{menu("/")}

<main id="main" class="log">
  <h1>Patch notes</h1>
  <p>On a PC with FloppaOS, open <b>Update FloppaOS</b> to get the newest version. Every change in detail: <a href="{repo}/blob/main/CHANGELOG.md">CHANGELOG.md</a>.</p>
{notes}
</main>

{page[page.index("<footer"):]}'''

    # ---- other texts ----
    for name in ("llms.txt",):
        text = (SITE / name).read_text(encoding="utf-8")
        out[SITE / name] = re.sub(r"Status: version .*?\(SHA-256 [0-9a-f]{64}\)\.",
                                  f"Status: newest version {version}; the ISO is version {iso['version']}, tested in virtual machines and on one real PC "
                                  f"(installed next to Windows without a USB stick); download https://floppaos.pages.dev/download/{file} (SHA-256 {iso['sha256']}).", text)
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    readme = fill(readme, "status", f"**Newest version: {version}** ([patch notes](https://floppaos.pages.dev/changelog/)).")
    readme = fill(readme, "iso", f"[{iso['version']}]({repo}/releases/tag/v{iso['tag']})")
    readme = fill(readme, "sum", f"SHA-256 `{iso['sha256']}`")
    out[ROOT / "README.md"] = readme
    guide = (ROOT / "docs/install-guide.md").read_text(encoding="utf-8")
    out[ROOT / "docs/install-guide.md"] = re.sub(r"floppaos-\d[\w.-]*?-x86_64\.iso", file, guide)
    sitemap = (SITE / "sitemap.xml").read_text(encoding="utf-8")
    out[SITE / "sitemap.xml"] = re.sub(r"(<loc>https://floppaos\.pages\.dev/(?:changelog/)?</loc>\s*)(?:<lastmod>[^<]*</lastmod>)?",
                                       lambda m: m[1] + f"<lastmod>{max(newest[1], '2026-12-24')}</lastmod>", sitemap)
    return out


def main():
    stale = [p for p, text in build().items() if p.read_text(encoding="utf-8") != text]
    if "--check" in sys.argv:
        if stale:
            raise SystemExit("Out of date, run tools/site.py and commit: " + ", ".join(str(p.relative_to(ROOT)) for p in stale))
        print("The website is up to date.")
        return
    for path, text in build().items():
        path.write_text(text, encoding="utf-8")
    print("Changed: " + (", ".join(str(p.relative_to(ROOT)) for p in stale) or "nothing"))


main()
