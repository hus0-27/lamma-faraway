// GET /join/<code>?h=<host>&f=<film>&n=<people>&w=<note>
// The invite page. The room code and the words come from the link itself; nothing is
// looked up or kept. The page gets link-preview tags so chat apps show the invite card.

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const clip = (s, n) => String(s || '').replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, n);

export default async function handler(req, res) {
  const q = req.query || {};
  const code = clip(q.code, 4000).replace(/[^A-Za-z0-9]/g, '');
  const host = clip(q.h, 40);
  const film = clip(q.f, 90);
  const note = clip(q.w, 80);
  const people = Math.max(0, Math.min(99, parseInt(q.n, 10) || 0));

  const origin = 'https://' + (req.headers['x-forwarded-host'] || req.headers.host);
  let page;
  try {
    const r = await fetch(origin + '/join.html');
    page = await r.text();
  } catch (e) {
    res.status(500).send('The invite page is out of reach right now.');
    return;
  }

  const title = host ? `${host} invites you to watch${film ? ' ' + film : ''}` : (film ? `Watch ${film} together` : 'You are invited to a Lamma room');
  const desc = 'Join the room in Lamma Faraway: everyone sees the same frame, from far away.';
  const og = new URLSearchParams();
  if (host) og.set('h', host);
  if (film) og.set('f', film);
  if (people) og.set('n', String(people));
  if (code) og.set('c', code.slice(0, 8));
  const image = origin + '/api/og?' + og.toString();
  const url = origin + (req.url || '/join');

  const meta = `<meta property="og:site_name" content="Lamma Faraway">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(desc)}">
<meta property="og:type" content="website">
<meta property="og:url" content="${esc(url)}">
<meta property="og:image" content="${esc(image)}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="description" content="${esc(desc)}">
<meta name="robots" content="noindex">
<script>window.DC_PROPS=${JSON.stringify({ code, host, film, note, people }).replace(/</g, '\\u003c')};</script>`;

  page = page.replace('<title>You\'re invited · Lamma Faraway</title>', `<title>${esc(title)} · Lamma Faraway</title>`).replace('<!--META-->', meta);
  res.setHeader('Content-Type', 'text/html; charset=utf-8');
  res.setHeader('Cache-Control', 'public, s-maxage=86400');
  res.status(200).send(page);
}
