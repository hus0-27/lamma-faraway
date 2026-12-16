import { ImageResponse } from '@vercel/og';

// GET /api/og?h=<host>&f=<film>&n=<people>&c=<code start>  → the invite card as a 1200×630 PNG.
// GET /api/og?home=1 → the site's own card.
export const config = { runtime: 'edge' };

const INK = '#16131C', CREAM = '#F2EBDD', DARK = '#0E0D12', AMBER = '#FFB547', GREY = '#4A4553';

async function plex(weight) {
  try {
    const css = await (await fetch(`https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@${weight}`)).text();
    const m = css.match(/src: url\((.+?)\) format\('(opentype|truetype)'\)/);
    if (!m) return null;
    return await (await fetch(m[1])).arrayBuffer();
  } catch (e) {
    return null;
  }
}

const el = (type, style, children) => ({ type, props: { style, children } });

export default async function handler(req) {
  const u = new URL(req.url);
  const q = (k, n) => (u.searchParams.get(k) || '').replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, n);
  const [w500, w600] = await Promise.all([plex(500), plex(600)]);
  const fonts = [];
  if (w500) fonts.push({ name: 'Plex', data: w500, weight: 500, style: 'normal' });
  if (w600) fonts.push({ name: 'Plex', data: w600, weight: 600, style: 'normal' });
  const family = fonts.length ? 'Plex' : 'sans-serif';

  if (u.searchParams.get('home')) {
    const tree = el('div', { width: 1200, height: 630, display: 'flex', position: 'relative', background: DARK, fontFamily: family }, [
      { type: 'img', props: { src: u.origin + '/og/landscape.jpg', width: 1200, height: 670, style: { position: 'absolute', left: 0, top: -20, width: 1200, height: 670, objectFit: 'cover' } } },
      el('div', { position: 'absolute', left: 0, top: 0, width: 1200, height: 630, background: 'linear-gradient(90deg, rgba(14,13,18,.86) 0%, rgba(14,13,18,.35) 55%, rgba(14,13,18,0) 100%)' }, ''),
      el('div', { position: 'absolute', left: 72, top: 0, height: 630, width: 640, display: 'flex', flexDirection: 'column', justifyContent: 'center', color: CREAM }, [
        el('div', { fontSize: 28, fontWeight: 600, color: AMBER, display: 'flex' }, 'Lamma Faraway'),
        el('div', { fontSize: 76, fontWeight: 600, lineHeight: 1.02, letterSpacing: '-0.03em', marginTop: 18, display: 'flex' }, 'so what we watching'),
        el('div', { fontSize: 30, fontWeight: 500, lineHeight: 1.35, marginTop: 24, color: '#E4DDEE', display: 'flex' }, 'Films together from far away. Free, private, no account.'),
      ]),
    ]);
    return new ImageResponse(tree, { width: 1200, height: 630, fonts, headers: { 'Cache-Control': 'public, max-age=86400, s-maxage=604800' } });
  }

  const host = q('h', 40), film = q('f', 90) || 'a film, together';
  const n = Math.max(0, Math.min(99, parseInt(q('n', 3), 10) || 0));
  const code = q('c', 8).replace(/[^A-Za-z0-9]/g, '').toUpperCase();
  const filmSize = film.length > 40 ? 46 : film.length > 22 ? 58 : 72;

  const tree = el('div', { width: 1200, height: 630, display: 'flex', background: DARK, padding: 40, fontFamily: family }, [
    el('div', { display: 'flex', width: 380, height: 550, borderRadius: '30px 10px 10px 30px', overflow: 'hidden' }, [
      { type: 'img', props: { src: u.origin + '/og/poster.jpg', width: 380, height: 570, style: { width: 380, height: 570, objectFit: 'cover' } } },
    ]),
    el('div', { display: 'flex', flexDirection: 'column', flex: 1, height: 550, background: CREAM, borderRadius: '10px 30px 30px 10px', borderLeft: '3px dashed #CFC8D8', padding: '44px 48px 40px 52px', color: INK }, [
      el('div', { display: 'flex', alignItems: 'center', fontSize: 24, fontWeight: 600 }, [
        { type: 'img', props: { src: u.origin + '/favicon-ink.png', width: 34, height: 34, style: { marginRight: 12 } } },
        'Lamma · you’re invited',
      ]),
      el('div', { display: 'flex', marginTop: 34, fontSize: 28, color: GREY, fontWeight: 500 }, host ? host + ' invites you to watch' : 'You are invited to watch'),
      el('div', { display: 'flex', marginTop: 8, fontSize: filmSize, lineHeight: 1.04, fontWeight: 600, letterSpacing: '-0.03em' }, film),
      el('div', { display: 'flex', marginTop: 'auto', alignItems: 'center', justifyContent: 'space-between' }, [
        el('div', { display: 'flex', fontSize: 26, color: GREY, fontWeight: 500 }, n > 0 ? n + ' already in' : 'Room open'),
        el('div', { display: 'flex', height: 60, padding: '0 24px', borderRadius: 30, background: INK, color: CREAM, fontSize: 26, fontWeight: 500, alignItems: 'center', letterSpacing: '0.06em' }, code ? code.slice(0, 4) + '-' + code.slice(4, 8) : 'JOIN'),
      ]),
    ]),
  ]);
  return new ImageResponse(tree, { width: 1200, height: 630, fonts, headers: { 'Cache-Control': 'public, max-age=86400, s-maxage=604800' } });
}
