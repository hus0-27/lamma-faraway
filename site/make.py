#!/usr/bin/env python3
"""Turn the design system's pages (site/design/*.dc.html, exported from the
"Lamma Faraway design system" canvas) into the website under site/public/.

The pages keep their own markup and logic; this only swaps the canvas's
runtime for public/js/dc.js, points pictures at public/b/, links the pages
to each other, and fills the download page from the latest release.

Run it again after exporting new versions of the pages:  python3 site/make.py
"""
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
DESIGN = HERE / "design"
OUT = HERE / "public"

SITE = "Lamma Faraway"
URL = "https://lamma-faraway.vercel.app"
BLURB = "Watch films together from far away. Free, private, no account: your friends join your room and everyone sees the same frame."

RUNTIME = '<script src="/js/preact.js"></script>\n<script src="/js/dc.js" defer></script>'

LINKS = {"Website.dc.html": "/", "Download.dc.html": "/download", "Terms.dc.html": "/terms"}


def head_extra(title, path, image=URL + "/api/og?home=1"):
    return f"""<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="description" content="{BLURB}">
<meta name="theme-color" content="#0E0D12">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<meta property="og:site_name" content="{SITE}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{BLURB}">
<meta property="og:type" content="website">
<meta property="og:url" content="{URL}{path}">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<meta property="og:image" content="{image}">
<meta name="twitter:card" content="summary_large_image">
<style>html{{background:#0E0D12}}x-dc{{display:none}}</style>"""


def common(text, title, path):
    if './support.js' not in text:
        raise SystemExit("a page lost its support.js line; check the export")
    text = text.replace('<script src="./support.js"></script>', RUNTIME)
    # The page's markup waits in a <template> so the browser doesn't draw or fetch it raw.
    text = text.replace("<x-dc>", '<template id="dc-page"><x-dc>', 1).replace("</x-dc>", "</x-dc></template>", 1)
    text = text.replace("</title>", "</title>\n" + head_extra(title, path), 1)
    text = re.sub(r"/_blob/([0-9a-f]{32})", r"/b/\1.webp", text)
    for old, new in LINKS.items():
        text = text.replace(f'href="{old}"', f'href="{new}"')
    return text


def must_replace(text, old, new, what):
    if old not in text:
        raise SystemExit(f"download page changed; can't find {what}")
    return text.replace(old, new)


def download_page(text):
    # Downloads go through /get/<kind>, which finds the file in the latest release.
    text = must_replace(text, "const REL = 'https://github.com/hus0-27/lamma-faraway/releases/latest/download/';",
                        "const REL = '/get/';", "REL")
    text = must_replace(text,
        "const FILES = { 'mac-arm': 'Lamma-[VERSION]-mac-apple-silicon.dmg', 'mac-intel': 'Lamma-[VERSION]-mac-intel.dmg', windows: 'Lamma-[VERSION]-windows-setup.exe' };",
        """const FILES = { 'mac-arm': 'mac-arm', 'mac-intel': 'mac-intel', windows: 'windows' };
function mb(n) { return n ? (n / 1048576).toFixed(0) + ' MB' : ''; }
function relMeta(rel, key) {
  const f = rel && rel.files && rel.files[key];
  if (!rel) return '';
  if (!f) return 'Not built yet · ';
  return [rel.version, mb(f.size)].filter(Boolean).join(' · ') + ' · ';
}""", "FILES")
    text = must_replace(text,
        "if (d && d.getHighEntropyValues)",
        "fetch('/api/release').then((r) => r.ok ? r.json() : null).then((rel) => { if (rel) this.setState({ rel }); }).catch(() => {});\n    if (d && d.getHighEntropyValues)",
        "mount")
    text = must_replace(text, "const { os, found, arch, copied } = this.state;",
                        "const { os, found, arch, copied, rel } = this.state;", "state")
    text = must_replace(text,
        "meta: isDesktop ? '[VERSION] · [SIZE] · ' + (os === 'mac' ? 'macOS [MIN VERSION] or later' : 'Windows 10 or 11, 64-bit') : '',",
        "meta: isDesktop ? relMeta(rel, os === 'mac' ? 'mac-' + arch : 'windows') + (os === 'mac' ? 'macOS ' + ((rel && rel.macMin) || '15') + ' or later' : 'Windows 10 or 11, 64-bit') : '',\n"
        "      sha: (() => { const f = rel && rel.files && rel.files[isDesktop ? (os === 'mac' ? 'mac-' + arch : 'windows') : 'windows']; return f && f.sha256 ? f.sha256 : (rel ? 'not published for this file' : 'loading…'); })(),",
        "meta")
    text = text.replace("macOS [MIN VERSION]+", "macOS ' + ((rel && rel.macMin) || '15') + '+")
    text = must_replace(text, "{ name: 'macOS · Intel', sub: 'Intel Macs · macOS ' + ((rel && rel.macMin) || '15') + '+', href: REL + FILES['mac-intel'], action: 'Download .dmg',",
        "{ name: 'macOS · Intel', sub: 'Intel Macs · macOS ' + ((rel && rel.macMin) || '15') + '+', href: REL + FILES['mac-intel'], action: rel && rel.files && !rel.files['mac-intel'] ? 'Not built yet' : 'Download .dmg',",
        "intel card")
    text = must_replace(text, "SHA-256 [CHECKSUM FROM THE RELEASE]", "SHA-256 {{sha}}", "checksum")
    if "[VERSION]" in text or "[SIZE]" in text or "[MIN VERSION]" in text:
        raise SystemExit("download page still has a placeholder")
    return text


def favicon(download_text):
    m = re.search(r'<svg width="30" height="30" viewBox="0 0 200 200".*?</svg>', download_text, re.S)
    if not m:
        raise SystemExit("can't find the logo mark")
    svg = m.group(0)
    svg = re.sub(r'^<svg width="30" height="30"', '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"', svg)
    svg = re.sub(r' style="[^"]*"', "", svg, count=1)
    svg = svg.replace(' aria-hidden="true"', "").replace("currentColor", "#FFB547")
    return svg


def main():
    pages = {
        "index.html": ("Website.dc.html", "Lamma Faraway · so what we watching", "/"),
        "download.html": ("Download.dc.html", "Download Lamma Faraway", "/download"),
        "terms.html": ("Terms.dc.html", "Lamma Faraway · Terms and privacy", "/terms"),
    }
    for out, (src, title, path) in pages.items():
        text = (DESIGN / src).read_text()
        if src == "Download.dc.html":
            (OUT / "favicon.svg").write_text(favicon(text))
            text = download_page(text)
        if src == "Terms.dc.html":
            text = text.replace("[DATE]", "16 December 2026")
        (OUT / out).write_text(common(text, title, path))
    # Parts the pages import, fetched by dc.js from /c/.
    for part in ["Avatar.dc.html", "InviteCard.dc.html"]:
        text = (DESIGN / part).read_text()
        text = re.sub(r"/_blob/([0-9a-f]{32})", r"/b/\1.webp", text)
        (OUT / "c" / part).write_text(text)
    print("site/public is up to date")


if __name__ == "__main__":
    main()
