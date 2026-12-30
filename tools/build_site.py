#!/usr/bin/env python3
"""Writes floppabeats.pages.dev into site/. No scripts, nothing from other addresses.
  build_site.py                                      the pages again
  build_site.py --release "what is new" linux windows   a new version: notes, checksums and where the downloads lie
Texts are here, the list of versions is site/changelog.json."""
import datetime, hashlib, html, json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
HOME = "https://floppabeats.pages.dev"
REPO = "https://github.com/KianFloppa/floppaos"
CODE = f"{REPO}/tree/floppa-beats"
FILES = {"linux": "FloppaBeats-linux-x86_64", "windows": "FloppaBeats.exe"}
log = json.loads((SITE / "changelog.json").read_text())

if sys.argv[1:2] == ["--release"]:
    version = next(l.split('"')[1] for l in (ROOT / "Cargo.toml").read_text().splitlines() if l.startswith("version"))
    today = datetime.date.today().isoformat()
    log = [{"version": version, "date": today, "notes": sys.argv[2]}] + [l for l in log if l["version"] != version]
    (SITE / "changelog.json").write_text(json.dumps(log, indent=1) + "\n")
    info = dict(log[0])
    for name, path in zip(FILES, sys.argv[3:5]):
        info[name] = {"file": FILES[name], "sha256": hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()}
    (SITE / "version.json").write_text(json.dumps(info, indent=1) + "\n")
    (SITE / "_redirects").write_text("".join(f"/{f} {REPO}/releases/download/floppa-beats-{version}/{f} 302\n" for f in FILES.values()))

e = html.escape
day = lambda d: f"{int(d[8:])} {datetime.date.fromisoformat(d):%B %Y}"
new = log[0] if log else {"version": "", "date": datetime.date.today().isoformat(), "notes": ""}
css = hashlib.sha256((SITE / "site.css").read_bytes()).hexdigest()[:8]


def page(path, title, say, body, index=True, extra=""):
    url = f"{HOME}/{path}"
    robots = "" if index else '<meta name="robots" content="noindex">\n'
    out = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{e(title)}</title>
<meta name="description" content="{e(say)}">
{robots}<meta name="msvalidate.01" content="9A0A752A0233CA00ADC194C65C154B3F">
<link rel="canonical" href="{url}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Floppa Beats">
<meta property="og:title" content="{e(title)}">
<meta property="og:description" content="{e(say)}">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{HOME}/og.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#08080a">
<link rel="icon" type="image/png" href="/icon.png">
<link rel="preload" href="/fonts/chakra-petch-latin-700-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/site.css?v={css}">
{extra}</head>
<body>
<header><div class="wrap"><a class="brand" href="/"><img src="/icon.png" alt="" width="32" height="32">Floppa Beats</a>
<nav><a href="/patch-notes/">Patch notes</a><a href="{CODE}">Code</a></nav></div></header>
<main><div class="wrap{'' if path == '' else ' page'}">
{body}
</div></main>
<footer><div class="wrap"><span>Made by <a href="https://kianfloppa.pages.dev/">KianFloppa</a></span><a href="https://kianfloppa.pages.dev/domains/">All my sites</a><a href="/privacy/">Privacy</a><a href="https://mein.online-impressum.de/kianfloppa/">Legal imprint</a></div></footer>
</body>
</html>
"""
    f = SITE / path / "index.html" if not path.endswith(".html") else SITE / path
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(out)


# the drums of the example song, step by step
steps = "".join(f'<i class="{c}"></i>' if c != "." else "<i></i>" for c in "k.h.c.h.k.h.c.hl")
page("", "Floppa Beats: make music on Linux and Windows", "A free, open source music maker for Linux and Windows: step patterns, piano roll, playlist, mixer with effects, drums and a synthesizer. No account.", f"""<h1>Make a beat in the next minute.</h1>
<div class="steps" aria-hidden="true">{steps}</div>
<p class="lede">Click some steps, add a bass line, put it on the playlist, export. Floppa Beats is one small program with its own drums and synthesizer, so there is nothing else to install.</p>
<div class="get"><a href="/{FILES['windows']}">Download for Windows</a><a href="/{FILES['linux']}">Download for Linux</a></div>
<p class="meta">Version {e(new['version'])}, {day(new['date'])}. Free, open source, no account. This is a first version, so expect rough edges.</p>
<a class="shot" href="/app.png"><img src="/app.png" width="1400" height="860" alt="Floppa Beats: sounds on the left, two patterns on the playlist, the piano roll with a melody below and the synthesizer on the right"></a>
<ul class="facts">
<li><b>Steps and piano roll</b>16 steps a bar for drums, a piano roll for melodies, up to 32 bars in each pattern.</li>
<li><b>Sounds included</b>8 drums and 6 synthesizer sounds to start from, all with knobs. Or drop in your own WAV, MP3, FLAC, OGG and AIFF files.</li>
<li><b>Mixer with effects</b>24 tracks and a master. Equalizer, filter, drive, compressor, pump, echo and reverb.</li>
<li><b>Exports what you hear</b>The same code plays and exports, as 24-bit WAV. MP3 and FLAC work when FFmpeg is installed.</li>
<li><b>Plays from your keyboard</b>The letter keys are a piano for the sound you picked. Space starts and stops.</li>
<li><b>Your song survives a crash</b>Unsaved work comes back at the next start.</li>
</ul>
<div class="text">
<section><h2>Windows</h2><p>Start the file. Windows may warn you because the app is new and not signed: More info, Run anyway.</p></section>
<section><h2>Linux</h2><p>Make the file runnable (right click, Properties, Permissions) and start it. On <a href="https://floppaos.pages.dev/">FloppaOS</a> you can add it in System Settings, Apps.</p></section>
<section><h2>Not there yet</h2><p>VST and CLAP plugins, recording, MIDI keyboards, knobs that move over time, and cutting sound files.</p></section>
</div>""", extra='<script type="application/ld+json">' + json.dumps({"@context": "https://schema.org", "@type": "SoftwareApplication", "name": "Floppa Beats", "applicationCategory": "MultimediaApplication", "operatingSystem": "Windows, Linux", "softwareVersion": new["version"], "url": HOME + "/", "image": HOME + "/og.png", "license": "https://opensource.org/license/mit", "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"}, "author": {"@type": "Person", "name": "KianFloppa", "url": "https://kianfloppa.pages.dev/"}}) + "</script>\n")
page("patch-notes/", "Patch notes – Floppa Beats", "What is new in every version of Floppa Beats, the free music maker for Linux and Windows.", "<h1>Patch notes</h1>\n<div class=\"text\">" + "".join(f"<section><h2>{e(l['version'])}</h2><p>{day(l['date'])}</p><p>{e(l['notes'])}</p></section>" for l in log) + "</div>")
page("privacy/", "Privacy – Floppa Beats", "What Floppa Beats and its website do with data: songs stay on your PC, no account, no tracking, no cookies.", """<h1>Privacy</h1>
<div class="text">
<section><h2>The program</h2><p>Your songs and sounds stay on your PC. There is no account and nothing is measured. Floppa Beats goes online only to look for a new version: at the start if you allowed it, or when you click "Check for updates". It then asks this website for the newest version number and downloads the file from GitHub if there is one.</p></section>
<section><h2>The website</h2><p>No cookies, no tracking, no ads. The pages come from Cloudflare and the downloads from GitHub. Both see your IP address, as every web server does, because they could not send you the page or file otherwise.</p></section>
<section><h2>Contact</h2><p>The <a href="https://mein.online-impressum.de/kianfloppa/">legal imprint</a> says how to reach us.</p></section>
</div>""")
page("404.html", "Page not found – Floppa Beats", "This page does not exist.", '<h1>This page is not here</h1><p><a href="/">Go to the start page</a></p>', index=False)
(SITE / "robots.txt").write_text(f"User-agent: *\nAllow: /\nSitemap: {HOME}/sitemap.xml\n")
(SITE / "sitemap.xml").write_text('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' + "".join(f"<url><loc>{HOME}/{p}</loc><lastmod>{d}</lastmod></url>\n" for p, d in [("", new["date"]), ("patch-notes/", new["date"]), ("privacy/", "2026-12-30")]) + "</urlset>\n")
(SITE / "llms.txt").write_text(f"""# Floppa Beats

> Free, open source (MIT) music maker for Linux and Windows by KianFloppa. Newest version: {new['version']} ({new['date']}).

Step patterns, piano roll, playlist, mixer with effects, own drums and synthesizer. Exports WAV, MP3 and FLAC. No plugins (VST, CLAP) and no recording yet.

- [Home and downloads]({HOME}/)
- [Patch notes]({HOME}/patch-notes/)
- [Privacy]({HOME}/privacy/)
- [Source code]({CODE})
- [All sites](https://kianfloppa.pages.dev/domains/)
""")
