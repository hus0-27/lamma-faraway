import type { Metadata } from 'next';
import { headers } from 'next/headers';
import Link from 'next/link';
import { InviteTicket } from '@/components/InviteTicket';
import { PageShell } from '@/components/PageShell';
import { SendLink } from '@/components/SendLink';
import { osOf } from '@/lib/os';
import { publicRelease } from '@/lib/release';
import { SITE } from '@/lib/site';
import { headcount, posterPath, roomCode, said } from '@/lib/words';

// /join/<code>?h=<host>&f=<film>&n=<people>&w=<note>&p=<TMDB poster path>
// Everything shown comes from the link itself: this site keeps no list of rooms. The link's words are
// part of the address, so they pass wherever addresses pass, and the page says so (the last lines).
type Props = { params: Promise<{ code: string }>; searchParams: Promise<Record<string, string | string[] | undefined>> };

// However the link is written (a name given twice, a stray %), the page still opens: see lib/words.ts.
async function read({ params, searchParams }: Props) {
  const [{ code }, q] = await Promise.all([params, searchParams]);
  return { code: roomCode(code), host: said(q.h, 40), film: said(q.f, 90), note: said(q.w, 80), people: headcount(q.n), poster: posterPath(q.p) };
}

export async function generateMetadata(props: Props): Promise<Metadata> {
  const { code, host, film, people, poster } = await read(props);
  const title = host ? `${host} invites you to watch${film ? ' ' + film : ''}` : film ? `Watch ${film} together` : 'You’re invited to a Lamma room';
  const og = new URLSearchParams();
  if (host) og.set('h', host);
  if (film) og.set('f', film);
  if (people) og.set('n', String(people));
  if (code) og.set('c', code.slice(0, 8));
  if (poster) og.set('p', poster);
  return {
    title, robots: { index: false },
    description: 'Join the room in Lamma Faraway: everyone sees the same frame, from far away.',
    openGraph: { title, description: 'Join the room in Lamma Faraway.', images: [{ url: `/api/og?${og}`, width: 1200, height: 630 }] },
    twitter: { card: 'summary_large_image', title },
  };
}

export default async function Join(props: Props) {
  const { code, host, film, note, people, poster } = await read(props);
  // A phone Lamma doesn't run on yet needs the invite moved to a computer. Android phones stop being one with their first release.
  const os = osOf((await headers()).get('user-agent') ?? '');
  const phone = os === 'ios' || (os === 'android' && !(await publicRelease())?.files.android);
  // Chat apps' own browsers keep invite links to themselves, so Android gets a button that names the app. Without it: the download page.
  const open = os === 'android' && code ? `intent://join/${code}#Intent;scheme=lamma;package=faraway.lamma;S.browser_fallback_url=${encodeURIComponent(SITE + '/download')};end` : '';
  const short = code ? `${code.slice(0, 4)}-${code.slice(4, 8)}`.toUpperCase() : 'LAMMA';
  const art = poster ? `https://image.tmdb.org/t/p/w500${poster}` : !film || film === 'The Long Ridge' ? '/art/p-poster.webp' : '/art/p-moon.webp';
  return (
    <div className="relative overflow-hidden">
      <img src="/art/still.webp" alt="" aria-hidden="true" className="pointer-events-none absolute inset-x-0 top-0 h-[70vh] w-full scale-110 object-cover opacity-30 blur-[50px] saturate-150" />
      <div className="pointer-events-none absolute inset-x-0 top-0 h-[70vh] bg-gradient-to-b from-transparent to-night" />
      <div className="relative">
        <PageShell cta={false}>
          <main className="col pt-4 md:pt-8">
            <div className="max-w-[920px]">
              <p className="rise-in eyebrow">you’re invited</p>
              <h1 className="rise-in mt-4 max-w-[16ch] text-[clamp(34px,5vw,60px)] font-semibold leading-[1.02] tracking-[-0.04em] text-balance" style={{ ['--i' as string]: 1 }}>
                {host ? `${host} saved you a seat` : 'Someone saved you a seat'}
              </h1>
              <div className="rise-in mt-10 -rotate-[1deg] drop-shadow-[0_40px_60px_rgba(0,0,0,.55)]" style={{ ['--i' as string]: 3 }}>
                <InviteTicket host={host} film={film || 'a film, together'} note={note} people={people} code={short} poster={art} />
              </div>
              {!code && <p className="mt-8 text-[16px] text-mist">This link has no room code in it. Ask whoever sent it to press Copy invite in Lamma again.</p>}

              {phone ? (
                <div className="rise-in mt-12 flex max-w-[460px] flex-col gap-3 rounded-[24px] bg-ink p-6 ring-1 ring-white/8" style={{ ['--i' as string]: 6 }}>
                  <p className="text-[19px] font-semibold">Open it on your computer</p>
                  <p className="text-[16px] leading-relaxed text-mist">Lamma runs on Mac and Windows. Send yourself this invite and open it there.</p>
                  <SendLink phone label="Send this to my computer" disabled={!code} />
                </div>
              ) : (
                <div className="rise-in mt-12 grid gap-4 sm:grid-cols-2" style={{ ['--i' as string]: 6 }}>
                  <div className="flex flex-col gap-3 rounded-[24px] bg-ink p-6 ring-1 ring-white/8">
                    <p className="text-[19px] font-semibold">Have Lamma?</p>
                    <p className="text-[16px] leading-relaxed text-mist">{open ? 'The room opens in the app. If nothing happens, copy the invite and paste it into Join a room.' : 'Copy the invite, open Lamma, and paste it into Join a room.'}</p>
                    {open && <a href={open} className="press btn-amber mt-auto inline-flex h-12 w-fit items-center rounded-full px-6 text-[15px] font-semibold">Open in Lamma</a>}
                    <SendLink phone={false} quiet={!!open} label="Copy the invite" disabled={!code} />
                  </div>
                  <div className="flex flex-col gap-3 rounded-[24px] bg-ink p-6 ring-1 ring-white/8">
                    <p className="text-[19px] font-semibold">Don’t have Lamma yet?</p>
                    <p className="text-[16px] leading-relaxed text-mist">It’s free, and the room waits.</p>
                    <Link href="/download" className="press btn-ghost mt-auto inline-flex h-12 w-fit items-center rounded-full px-6 text-[15px] font-semibold">Get Lamma</Link>
                  </div>
                </div>
              )}
              <p className="mt-8 max-w-[62ch] text-[14px] leading-relaxed text-dim">You’ll need your own copy of the film. Getting it from a friend in the room is coming soon. Only play files you have the right to. The room lives on your friends’ computers, not on this website: this page only shows the invite.</p>
              <p className="mt-3 max-w-[62ch] text-[14px] leading-relaxed text-dim">This link is the key to the room. It works whenever the room is open, for anyone who has it, so pass it only to the people you want there. The name and the film’s title above are written in the link itself, so this website and the app that carried the link can read them too.</p>
            </div>
          </main>
        </PageShell>
      </div>
    </div>
  );
}
