import { latest } from './_release.js';

// GET /api/release: the version, sizes and checksums the download page shows.
export default async function handler(req, res) {
  try {
    const rel = await latest();
    const files = {};
    for (const [k, f] of Object.entries(rel.files)) files[k] = { name: f.name, size: f.size, sha256: f.sha256, updated: f.updated };
    res.setHeader('Cache-Control', 's-maxage=300, stale-while-revalidate=3600');
    res.status(200).json({ version: rel.version, published: rel.published, macMin: process.env.MAC_MIN || '14', files });
  } catch (e) {
    res.setHeader('Cache-Control', 's-maxage=30');
    res.status(502).json({ error: 'The release list is out of reach right now.' });
  }
}
