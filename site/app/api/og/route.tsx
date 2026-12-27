import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ImageResponse } from 'next/og';

// GET /api/og?h=<host>&f=<film>&n=<people>&c=<code start>  → the invite as a 1200×630 card.
// GET /api/og?home=1 → the site's own card.
const INK = '#16131C', CREAM = '#F2EBDD', NIGHT = '#0E0D12', AMBER = '#FFB547', GREY = '#4A4553';

async function plex(weight: number) {
  try {
    const css = await (await fetch(`https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@${weight}`)).text();
    const m = css.match(/src: url\((.+?)\) format\('(opentype|truetype)'\)/);
    return m ? await (await fetch(m[1])).arrayBuffer() : null;
  } catch { return null; }
}

// Pictures are read from the site's own files, as data, so no request leaves the server for them.
const pics = new Map<string, string>();
async function pic(name: string, type: string) {
  if (!pics.has(name)) pics.set(name, `data:${type};base64,` + (await readFile(join(process.cwd(), 'public', name))).toString('base64'));
  return pics.get(name)!;
}

export async function GET(req: Request) {
  const u = new URL(req.url);
  const q = (k: string, n: number) => (u.searchParams.get(k) || '').replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, n);
  const [w500, w600, poster, land, ink] = await Promise.all([plex(500), plex(600), pic('og/poster.jpg', 'image/jpeg'), pic('og/landscape.jpg', 'image/jpeg'), pic('favicon-ink.png', 'image/png')]);
  const fonts = [
    ...(w500 ? [{ name: 'Plex', data: w500, weight: 500 as const, style: 'normal' as const }] : []),
    ...(w600 ? [{ name: 'Plex', data: w600, weight: 600 as const, style: 'normal' as const }] : []),
  ];
  const family = fonts.length ? 'Plex' : 'sans-serif';
  const cache = { 'Cache-Control': 'public, max-age=86400, s-maxage=604800' };

  if (u.searchParams.get('home')) {
    return new ImageResponse(
      <div style={{ width: 1200, height: 630, display: 'flex', position: 'relative', background: NIGHT, fontFamily: family }}>
        <img src={land} width={1200} height={670} style={{ position: 'absolute', left: 0, top: -40, width: 1200, height: 670, objectFit: 'cover' }} />
        <div style={{ position: 'absolute', left: 0, top: 0, width: 1200, height: 630, background: 'linear-gradient(0deg, rgba(14,13,18,.96) 0%, rgba(14,13,18,.82) 28%, rgba(14,13,18,0) 52%)' }} />
        {/* On the seats, where nobody's face is. */}
        <div style={{ position: 'absolute', left: 64, bottom: 46, width: 1072, display: 'flex', flexDirection: 'column', color: CREAM }}>
          <div style={{ fontSize: 28, fontWeight: 600, color: AMBER, display: 'flex' }}>Lamma Faraway</div>
          <div style={{ fontSize: 76, fontWeight: 600, lineHeight: 1, letterSpacing: '-0.04em', marginTop: 10, display: 'flex' }}>so what we watching</div>
          <div style={{ fontSize: 30, fontWeight: 500, lineHeight: 1.35, marginTop: 14, color: '#E4DDEE', display: 'flex' }}>Your own films, together, on the same second.</div>
        </div>
      </div>,
      { width: 1200, height: 630, fonts, headers: cache },
    );
  }

  const host = q('h', 40), film = q('f', 90) || 'a film, together';
  const n = Math.max(0, Math.min(99, parseInt(q('n', 3), 10) || 0));
  const code = q('c', 24).replace(/[^A-Za-z0-9]/g, '').slice(0, 8).toUpperCase();
  const p = u.searchParams.get('p') || '';
  // The film's own poster when the link carries a TMDB poster path; otherwise Lamma's art.
  const art = /^\/[A-Za-z0-9]{6,40}\.(jpg|png)$/.test(p) ? `https://image.tmdb.org/t/p/w500${p}` : poster;
  const size = film.length > 40 ? 46 : film.length > 22 ? 58 : 72;
  // The same ticket as on the site: a cream card, the poster tilted on its stub, a dashed cut line.
  return new ImageResponse(
    <div style={{ width: 1200, height: 630, display: 'flex', background: NIGHT, padding: 44, fontFamily: family }}>
      <div style={{ display: 'flex', width: 1112, height: 542, background: CREAM, borderRadius: 36, color: INK }}>
        <div style={{ display: 'flex', width: 360, height: 542, alignItems: 'center', justifyContent: 'center' }}>
          <img src={art} width={270} height={405} style={{ width: 270, height: 405, objectFit: 'cover', borderRadius: 18, transform: 'rotate(-4deg)', boxShadow: '0 24px 48px rgba(0,0,0,.45)' }} />
        </div>
        <div style={{ display: 'flex', width: 0, height: 470, marginTop: 36, borderLeft: '3px dashed #B9B0A2' }} />
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: '48px 52px 44px 52px' }}>
          <div style={{ display: 'flex', alignItems: 'center', fontSize: 24, fontWeight: 600 }}>
            <img src={ink} width={34} height={34} style={{ marginRight: 12 }} />Lamma · invite
          </div>
          <div style={{ display: 'flex', marginTop: 36, fontSize: 28, color: GREY, fontWeight: 500 }}>{host ? `${host} invites you to watch` : 'You are invited to watch'}</div>
          <div style={{ display: 'flex', marginTop: 8, fontSize: size, lineHeight: 1.04, fontWeight: 600, letterSpacing: '-0.03em' }}>{film}</div>
          <div style={{ display: 'flex', marginTop: 'auto', alignItems: 'center', justifyContent: 'space-between' }}>
            <div style={{ display: 'flex', fontSize: 26, color: GREY, fontWeight: 500 }}>{n > 0 ? `${n} already in` : 'Room open'}</div>
            <div style={{ display: 'flex', height: 60, padding: '0 24px', borderRadius: 30, background: INK, color: CREAM, fontSize: 26, fontWeight: 500, alignItems: 'center', letterSpacing: '0.06em' }}>{code ? `${code.slice(0, 4)}-${code.slice(4, 8)}` : 'JOIN'}</div>
          </div>
        </div>
      </div>
    </div>,
    { width: 1200, height: 630, fonts, headers: cache },
  );
}
