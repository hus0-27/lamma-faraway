# Lamma Faraway website

The landing page, download page, terms and invite pages, served by Vercel from this folder
(project root directory: `site`).

- `design/` holds the pages exported from the "Lamma Faraway design system" canvas.
  `python3 site/make.py` turns them into `public/` (run it after exporting new versions).
- `public/js/dc.js` draws those pages in the browser with Preact (`public/js/preact.js`, MIT).
- `api/release.js` (`/api/release`) and `api/get.js` (`/get/mac-arm`, `/get/windows`, …) read the
  `latest` GitHub release. While the repository is private, set `GITHUB_TOKEN` in Vercel to a
  fine-grained token with read-only Contents access to this repository.
- `api/join.js` serves `/join/<code>?h=<host>&f=<film>&n=<people>`: the invite page, with a
  link preview drawn by `api/og.js`. Nothing is stored; everything comes from the link.
