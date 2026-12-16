// What the latest Lamma release holds, read from GitHub. Shared by /api/release and /get.
// GITHUB_TOKEN (optional, read-only "Contents" access to the repository) lets the site read
// releases while the repository is private; with a public repository it isn't needed.

export const REPO = process.env.LAMMA_REPO || 'hus0-27/lamma-faraway';

function headers(extra) {
  const h = { 'User-Agent': 'lamma-site', Accept: 'application/vnd.github+json', ...(extra || {}) };
  if (process.env.GITHUB_TOKEN) h.Authorization = 'Bearer ' + process.env.GITHUB_TOKEN;
  return h;
}

// Which file is which, by its name.
function kindOf(name) {
  const n = name.toLowerCase();
  if (n.endsWith('.dmg')) return /x86_64|x64|intel/.test(n) ? 'mac-intel' : 'mac-arm';
  if (n.endsWith('setup.exe')) return 'windows';
  if (n.endsWith('windows.zip')) return 'windows-zip';
  if (n.endsWith('.apk')) return 'android';
  return null;
}

let cached = null;
let cachedAt = 0;

export async function latest() {
  if (cached && Date.now() - cachedAt < 120000) return cached;
  const r = await fetch(`https://api.github.com/repos/${REPO}/releases/tags/latest`, { headers: headers() });
  if (!r.ok) throw new Error('GitHub answered ' + r.status);
  const rel = await r.json();
  const files = {};
  let version = '';
  for (const a of rel.assets || []) {
    const kind = kindOf(a.name);
    if (!kind) continue;
    const m = a.name.match(/(\d+\.\d+\.\d+)/);
    if (m && !version) version = m[1];
    files[kind] = {
      name: a.name,
      size: a.size,
      sha256: a.digest && a.digest.startsWith('sha256:') ? a.digest.slice(7) : null,
      api: a.url,
      direct: a.browser_download_url,
      updated: a.updated_at,
    };
  }
  cached = { version: version ? 'v' + version : '', published: rel.published_at, files };
  cachedAt = Date.now();
  return cached;
}

// Where the browser should go to download one file.
export async function downloadUrl(file) {
  if (!process.env.GITHUB_TOKEN) return file.direct;
  // Private repository: GitHub answers the asset API with a short-lived signed link.
  const r = await fetch(file.api, { headers: headers({ Accept: 'application/octet-stream' }), redirect: 'manual' });
  const to = r.headers.get('location');
  if (r.status >= 300 && r.status < 400 && to) return to;
  throw new Error('GitHub gave no download link (' + r.status + ')');
}
