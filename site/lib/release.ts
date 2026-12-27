// The latest Lamma release on GitHub. Shared by the pages (at build time, refreshed every
// five minutes), /api/release and /get/<kind>.
// GITHUB_TOKEN (optional, a fine-grained token with read-only "Contents" access to the
// repository) lets the site read releases while the repository is private.
// The app itself reads /api/release too, to offer updates (core/src/updates.rs). Since 0.3.1 it
// believes only `sealed` and `seal`, which this site passes on and cannot make (see `seal` below).
// Versions before that read `notes` and each file's `version`, `size` and `sha256`: keep them.

export const REPO = process.env.LAMMA_REPO || 'hus0-27/lamma-faraway';
export const MAC_MIN = process.env.MAC_MIN || '15';

export type Kind = 'mac-arm' | 'mac-intel' | 'windows' | 'windows-zip' | 'android';
export type ReleaseFile = { name: string; version: string | null; size: number; sha256: string | null; api: string; direct: string; updated: string };
export type Release = { version: string; notes: string[]; published: string | null; files: Partial<Record<Kind, ReleaseFile>> };
/** What the browser may see (no API addresses). */
export type PublicRelease = { version: string; notes: string[]; macMin: string; files: Partial<Record<Kind, { version: string | null; size: number; sha256: string | null }>> };

/** GitHub's own two places for this repository: its API, and the files of its releases. */
const API = `https://api.github.com/repos/${REPO}/`;
const FILES = `https://github.com/${REPO}/releases/download/`;

/** Whether `url` is an address inside `place`. */
export function inside(url: unknown, place: string): url is string {
  if (typeof url !== 'string' || url.length > 2000) return false;
  try {
    const u = new URL(url), p = new URL(place);
    return u.origin === p.origin && !u.username && !u.password && u.pathname.toLowerCase().startsWith(p.pathname.toLowerCase());
  } catch {
    return false;
  }
}

/** The token is for GitHub's API for this repository: it is sent there and nowhere else. */
function headers(url: string, extra?: Record<string, string>) {
  const h: Record<string, string> = { 'User-Agent': 'lamma-site', Accept: 'application/vnd.github+json', ...extra };
  if (process.env.GITHUB_TOKEN && inside(url, API)) h.Authorization = 'Bearer ' + process.env.GITHUB_TOKEN;
  return h;
}

function kindOf(name: string): Kind | null {
  const n = name.toLowerCase();
  if (n.endsWith('.dmg')) return /x86_64|x64|intel/.test(n) ? 'mac-intel' : 'mac-arm';
  if (n.endsWith('setup.exe')) return 'windows';
  if (n.endsWith('windows.zip')) return 'windows-zip';
  if (n.endsWith('.apk')) return 'android';
  return null;
}

/**
 * What GitHub says about the release. Without a token GitHub answers only so many questions an hour
 * from one address, and Vercel's addresses are shared, so there is a second way: the same answer,
 * which the build keeps beside the files as release.json (scripts/publish-release.sh).
 */
async function ask() {
  const ways: [string, RequestInit][] = [
    [`${API}releases/tags/latest`, { headers: headers(`${API}releases/tags/latest`) }],
    [`${FILES}latest/release.json`, {}],
  ];
  let last = 'nothing';
  for (const [url, how] of ways) {
    try {
      const r = await fetch(url, { ...how, next: { revalidate: 300 } });
      if (r.ok) return await r.json();
      last = String(r.status);
    } catch (e) { last = String(e); }
  }
  throw new Error('GitHub answered ' + last);
}

export async function latest(): Promise<Release> {
  const rel = await ask();
  const files: Release['files'] = {};
  let version = '';
  const newer = (a: string, b: string) => a.localeCompare(b, 'en', { numeric: true }) > 0;
  for (const a of Array.isArray(rel?.assets) ? rel.assets : []) {
    // A download is one of this repository's release files on GitHub, whatever the list says.
    if (typeof a?.name !== 'string' || !inside(a.browser_download_url, FILES)) continue;
    const kind = kindOf(a.name);
    if (!kind) continue;
    const m = String(a.name).match(/(\d+\.\d+\.\d+)/);
    if (m && (!version || newer(m[1], version))) version = m[1];
    // While a release is going out, the old file can still be there beside the new one.
    const had = files[kind]?.version;
    if (had && !(m && newer(m[1], had))) continue;
    files[kind] = {
      name: a.name, version: m ? m[1] : null, size: typeof a.size === 'number' ? a.size : 0, updated: String(a.updated_at ?? ''),
      sha256: typeof a.digest === 'string' && /^sha256:[0-9a-f]{64}$/.test(a.digest) ? a.digest.slice(7) : null,
      api: inside(a.url, API) ? a.url : '', direct: a.browser_download_url,
    };
  }
  // What's new: the lines of NEWS.md, which the build puts in the release's text.
  const notes = String(rel?.body || '').split(/\r?\n/).filter((l) => l.startsWith('- ')).map((l) => l.slice(2).trim().slice(0, 400)).slice(0, 40);
  return { version: version ? 'v' + version : '', notes, published: typeof rel?.published_at === 'string' ? rel.published_at : null, files };
}

export async function publicRelease(): Promise<PublicRelease | null> {
  try {
    const rel = await latest();
    const files: PublicRelease['files'] = {};
    for (const [k, f] of Object.entries(rel.files)) if (f) files[k as Kind] = { version: f.version, size: f.size, sha256: f.sha256 };
    return { version: rel.version, notes: rel.notes, macMin: MAC_MIN, files };
  } catch {
    return null;
  }
}

export type Seal = { sealed: string; seal: string };

/**
 * The list of the release's files as Hussam sealed it on his Mac, and the seal on it
 * (scripts/seal-release.sh puts them beside the files as release.seal.json). Both are passed on
 * letter for letter: the app checks the seal itself, against keys that are inside it, so nothing
 * this site or GitHub says without it can make a friend's Lamma install anything.
 */
export async function seal(): Promise<Seal | null> {
  try {
    const r = await fetch(`${FILES}latest/release.seal.json`, { next: { revalidate: 300 } });
    if (!r.ok) return null;
    const j = await r.json();
    if (typeof j?.sealed !== 'string' || typeof j?.seal !== 'string' || j.sealed.length > 20000 || j.seal.length > 200) return null;
    return { sealed: j.sealed, seal: j.seal };
  } catch {
    return null;
  }
}

/** Where the browser should go to download one file. */
export async function downloadUrl(file: ReleaseFile): Promise<string> {
  if (!process.env.GITHUB_TOKEN || !inside(file.api, API)) return file.direct;
  // Private repository: GitHub answers the asset API with a short-lived signed link.
  const r = await fetch(file.api, { headers: headers(file.api, { Accept: 'application/octet-stream' }), redirect: 'manual', cache: 'no-store' });
  const to = r.headers.get('location');
  if (r.status >= 300 && r.status < 400 && to) return to;
  throw new Error('GitHub gave no download link (' + r.status + ')');
}
