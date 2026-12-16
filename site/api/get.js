import { latest, downloadUrl } from './_release.js';

// GET /get/<kind> (mac-arm, mac-intel, windows, windows-zip, android): sends the browser to
// that file in the latest release. A file that isn't built yet goes back to the download page.
export default async function handler(req, res) {
  const kind = String((req.query && req.query.file) || '').toLowerCase();
  try {
    const rel = await latest();
    const file = rel.files[kind];
    if (!file) {
      res.setHeader('Cache-Control', 's-maxage=60');
      res.redirect(302, '/download?soon=' + encodeURIComponent(kind));
      return;
    }
    const to = await downloadUrl(file);
    res.setHeader('Cache-Control', 'no-store');
    res.redirect(302, to);
  } catch (e) {
    res.setHeader('Cache-Control', 'no-store');
    res.redirect(302, '/download?error=1');
  }
}
