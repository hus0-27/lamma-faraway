// The site's own small checks. Run with `npm test` (Node's built-in runner; nothing to install).
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

process.env.GITHUB_TOKEN = 'a-made-up-token-for-this-test';
const { latest, downloadUrl, inside, REPO } = await import('../lib/release.ts');
const { said, roomCode, posterPath, headcount, plain } = await import('../lib/words.ts');
const { default: config, policy } = await import('../next.config.mjs');

const API = `https://api.github.com/repos/${REPO}/`;
const FILES = `https://github.com/${REPO}/releases/download/`;

/** Answer the site's questions from `answers` (address → what to say), and note who was told the token. */
function pretend(answers) {
  const told = [];
  globalThis.fetch = async (url, how = {}) => {
    const h = new Headers(how.headers || {});
    if (h.get('authorization')) told.push(String(url));
    const answer = answers[String(url)];
    if (!answer) return new Response('no', { status: 503 });
    return typeof answer === 'function' ? answer() : new Response(JSON.stringify(answer), { status: 200 });
  };
  return told;
}

test('the token goes to GitHub\'s API for this repository and nowhere else', async () => {
  // GitHub's API does not answer, and the list kept beside the release names other addresses.
  const list = {
    body: '- Something new\n- ' + 'x'.repeat(5000),
    assets: [
      { name: 'Lamma-Faraway-9.9.9-Setup.exe', size: 5, digest: 'sha256:' + 'a'.repeat(64), url: 'https://elsewhere.example/asset/1', browser_download_url: 'https://elsewhere.example/Lamma-Faraway-9.9.9-Setup.exe' },
      { name: 'Lamma-Faraway-9.9.9.dmg', size: 5, digest: 'sha256:' + 'b'.repeat(64), url: 'https://elsewhere.example/asset/2', browser_download_url: `${FILES}latest/Lamma-Faraway-9.9.9.dmg` },
      { name: 'Lamma-Faraway-9.9.9-Android.apk', size: 'big', digest: 'not one', url: `${API}releases/assets/3`, browser_download_url: `${FILES}../../../../someone/else/releases/download/latest/x.apk` },
      'not a file at all',
    ],
  };
  const told = pretend({ [`${FILES}latest/release.json`]: list });
  const release = await latest();
  assert.deepEqual(Object.keys(release.files), ['mac-arm'], 'only this repository\'s own release files are offered');
  const mac = release.files['mac-arm'];
  assert.equal(mac.api, '');
  assert.equal(await downloadUrl(mac), `${FILES}latest/Lamma-Faraway-9.9.9.dmg`);
  assert.equal(await downloadUrl({ ...mac, api: 'https://elsewhere.example/asset/2' }), mac.direct);
  assert.deepEqual(told, [`${API}releases/tags/latest`], 'the token was sent somewhere else');
  assert.equal(release.notes.length, 2);
  assert.ok(release.notes[1].length <= 400);
});

test('with GitHub answering, a download is the link GitHub signs', async () => {
  const asset = `${API}releases/assets/42`;
  const told = pretend({
    [`${API}releases/tags/latest`]: { body: '', assets: [{ name: 'Lamma-Faraway-1.2.3-Setup.exe', size: 7, digest: 'sha256:' + 'c'.repeat(64), updated_at: 'now', url: asset, browser_download_url: `${FILES}latest/Lamma-Faraway-1.2.3-Setup.exe` }] },
    [asset]: () => new Response(null, { status: 302, headers: { location: 'https://release-assets.githubusercontent.com/signed' } }),
  });
  const release = await latest();
  assert.equal(release.version, 'v1.2.3');
  assert.equal(release.files.windows.sha256, 'c'.repeat(64));
  assert.equal(await downloadUrl(release.files.windows), 'https://release-assets.githubusercontent.com/signed');
  assert.deepEqual(told, [`${API}releases/tags/latest`, asset]);
});

test('an address is inside a place only when it really is', () => {
  assert.ok(inside(`${FILES}latest/a.dmg`, FILES));
  assert.ok(inside(`${FILES.toUpperCase().replace('HTTPS', 'https')}latest/a.dmg`, FILES));
  for (const other of [`${FILES}../../../x`, FILES.replace('github.com', 'github.com.elsewhere.example'), FILES.replace('https://', 'https://someone@'), FILES.replace('https', 'http'), 'not an address', 5, null, undefined]) {
    assert.ok(!inside(other, FILES), String(other));
  }
});

test('an invite link opens however it is written', () => {
  assert.equal(roomCode('abcd%20efgh'), 'abcdefgh');
  assert.equal(roomCode('ab%zz-cd%'), 'abzzcd');
  assert.equal(plain('%E0%A4%A'), '%E0%A4%A');
  assert.equal(roomCode(['abcd1234', 'other']), 'abcd1234');
  assert.equal(said(['Ana', 'Ben'], 40), 'Ana');
  assert.equal(said(undefined, 40), '');
  assert.equal(headcount(['3', '9']), 3);
  assert.equal(headcount('many'), 0);
  assert.equal(headcount('1000'), 99);
  assert.equal(posterPath('/kqjL17yufvn9OVLyXYpvtyrFfak.jpg'), '/kqjL17yufvn9OVLyXYpvtyrFfak.jpg');
  assert.equal(posterPath('//elsewhere.example/x.jpg'), '');
  assert.equal(posterPath(['/kqjL17yufvn9OVLyXYpvtyrFfak.jpg', 'x']), '/kqjL17yufvn9OVLyXYpvtyrFfak.jpg');
});

test('words from a link read the way they are written', () => {
  // Marks that turn the writing direction around are dropped; Arabic and joined emoji stay whole.
  assert.equal(said('Ana\u202Egpj.exe', 40), 'Anagpj.exe');
  assert.equal(said('\u2066Ana\u2069\n\tsays\u0000hi', 40), 'Ana  says hi');
  assert.equal(said('حسام', 40), 'حسام');
  assert.equal(said('👨‍👩‍👧 film night', 40), '👨‍👩‍👧 film night');
  assert.equal(said('😀😀😀', 2), '😀😀', 'a letter was cut in half');
  assert.equal(said('a'.repeat(500), 90).length, 90);
});

test('every page says what it may load and that nobody may frame it', async () => {
  const all = (await config.headers()).find((rule) => rule.source === '/:path*').headers;
  const header = (key) => all.find((h) => h.key === key)?.value ?? '';
  assert.equal(header('Content-Security-Policy'), policy);
  for (const part of ["default-src 'self'", "object-src 'none'", "base-uri 'self'", "form-action 'self'", "frame-ancestors 'none'", "frame-src 'none'", "connect-src 'self'", "font-src 'self'", "img-src 'self' data: https://image.tmdb.org"]) {
    assert.ok(policy.split('; ').includes(part), part);
  }
  assert.ok(!/\*|vercel\.live|googleapis|unsafe-eval/.test(policy.replace("'unsafe-eval'", process.env.NODE_ENV === 'production' ? "'unsafe-eval'" : '')), policy);
  assert.equal(header('X-Frame-Options'), 'DENY');
  assert.equal(header('X-Content-Type-Options'), 'nosniff');
  assert.match(header('Permissions-Policy'), /camera=\(\), microphone=\(\), geolocation=\(\)/);
  assert.equal(config.poweredByHeader, false);
});

test('the invite picture is made from the site\'s own files', async () => {
  const maker = await readFile(new URL('../app/api/og/route.tsx', import.meta.url), 'utf8');
  assert.ok(!/fonts\.googleapis|fonts\.gstatic/.test(maker), 'the picture maker asks another site for its fonts');
  for (const font of ['IBMPlexSans-Medium.ttf', 'IBMPlexSans-SemiBold.ttf']) {
    assert.ok(maker.includes(font));
    assert.ok((await readFile(new URL('../public/og/' + font, import.meta.url))).length > 100_000, font);
  }
});

test('the join page says plainly what an invite link is', async () => {
  const page = await readFile(new URL('../app/join/[code]/page.tsx', import.meta.url), 'utf8');
  // The link is a key, and its words travel inside it.
  assert.ok(page.includes('This link is the key to the room. It works whenever the room is open, for anyone who has it'));
  assert.ok(page.includes('are written in the link itself, so this website and the app that carried the link can read them too.'));
  // And nothing on the page or in its notes promises more than that.
  assert.ok(!/nothing is looked up or kept/i.test(page));
});
