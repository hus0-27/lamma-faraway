# Lamma Faraway website

Next.js (App Router) on Vercel, project root `site/`. Built from the "Lamma Faraway design
system" canvas (website V2), with GSAP (ScrollTrigger, SplitText, DrawSVG, MotionPath) and
Lenis for the scroll scenes.

- `app/page.tsx`: the landing page. Its scenes live in `components/landing/`.
- `app/download`, `app/terms`: the download and terms pages.
- `app/join/[code]`: the page an invite link opens (`/join/<code>?h=<host>&f=<film>&n=<people>`),
  with a link preview drawn by `app/api/og`. Nothing is stored; it all comes from the link.
- `app/get/[file]` and `app/api/release`: read the `latest` GitHub release. While the
  repository is private, set `GITHUB_TOKEN` in Vercel (fine-grained, read-only Contents).
- `public/b/`: pictures from the design system, by their id there.
- `public/faces/`: the 20 characters in 20 moods, 160 px each, 256 px for the happy faces that are shown large. Kept for a year by browsers: new
  pictures need a new folder name (here, in `components/Face.tsx` and in `next.config.mjs`).

Run it: `cd site && npm install && npm run dev`.
