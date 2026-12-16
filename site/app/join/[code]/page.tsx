import type { Metadata } from 'next';
import Link from 'next/link';
import { InviteTicket } from '@/components/InviteTicket';
import { PageShell } from '@/components/PageShell';
import { CopyInvite } from './CopyInvite';

// /join/<code>?h=<host>&f=<film>&n=<people>&w=<note>
// Everything shown comes from the link itself; nothing is looked up or kept.
type Props = { params: Promise<{ code: string }>; searchParams: Promise<Record<string, string | undefined>> };

const clip = (s: string | undefined, n: number) => (s || '').replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, n);
async function read({ params, searchParams }: Props) {
  const [{ code }, q] = await Promise.all([params, searchParams]);
  const clean = decodeURIComponent(code).replace(/[^A-Za-z0-9]/g, '').slice(0, 4000);
  return { code: clean, host: clip(q.h, 40), film: clip(q.f, 90), note: clip(q.w, 80), people: Math.max(0, Math.min(99, parseInt(q.n || '', 10) || 0)) };
}

export async function generateMetadata(props: Props): Promise<Metadata> {
  const { code, host, film, people } = await read(props);
  const title = host ? `${host} invites you to watch${film ? ' ' + film : ''}` : film ? `Watch ${film} together` : 'You’re invited to a Lamma room';
  const og = new URLSearchParams();
  if (host) og.set('h', host);
  if (film) og.set('f', film);
  if (people) og.set('n', String(people));
  if (code) og.set('c', code.slice(0, 8));
  return {
    title, robots: { index: false },
    description: 'Join the room in Lamma Faraway: everyone sees the same frame, from far away.',
    openGraph: { title, description: 'Join the room in Lamma Faraway.', images: [{ url: `/api/og?${og}`, width: 1200, height: 630 }] },
    twitter: { card: 'summary_large_image', title },
  };
}

export default async function Join(props: Props) {
  const { code, host, film, note, people } = await read(props);
  const short = code ? `${code.slice(0, 4)}-${code.slice(4, 8)}`.toUpperCase() : 'LAMMA';
  return (
    <div className="relative overflow-hidden">
      <img src="/b/929ea1cba3abdd17ce61091ece450807.webp" alt="" aria-hidden="true" className="pointer-events-none absolute inset-x-0 top-0 h-[70vh] w-full scale-110 object-cover opacity-35 blur-[50px] saturate-150" />
      <div className="pointer-events-none absolute inset-x-0 top-0 h-[70vh] bg-gradient-to-b from-transparent to-night" />
      <div className="relative">
        <PageShell back={false}>
          <main className="mx-auto max-w-[960px] px-5 pt-4 md:pt-10">
            <p className="eyebrow text-center">you’re invited</p>
            <h1 className="mx-auto mt-4 max-w-[18ch] text-center text-[clamp(34px,5vw,60px)] font-semibold leading-[1.02] tracking-[-0.04em] text-balance">
              {host ? `${host} saved you a seat` : 'Someone saved you a seat'}
            </h1>
            <div className="mt-10 -rotate-[1deg] drop-shadow-[0_40px_60px_rgba(0,0,0,.55)]">
              <div className="aspect-[1000/600] w-full sm:aspect-[1000/430] [&>[data-ticket]]:h-full">
                <InviteTicket host={host} film={film || 'a film, together'} note={note} people={people} code={short} />
              </div>
            </div>
            {!code && <p className="mt-8 text-center text-[16px] text-mist">This link has no room code in it. Ask whoever sent it to press Copy invite in Lamma again.</p>}
            <div className="mt-14 grid gap-4 sm:grid-cols-2">
              <div className="flex flex-col gap-3 rounded-[22px] bg-ink p-6 ring-1 ring-white/8">
                <p className="tc">1 · get Lamma</p>
                <p className="text-[17px] leading-relaxed">Free for Mac and Windows, no account. Skip this if you have it.</p>
                <Link href="/download" className="press btn-amber mt-auto inline-flex h-12 w-fit items-center rounded-full px-6 text-[15px] font-semibold">Download Lamma</Link>
              </div>
              <div className="flex flex-col gap-3 rounded-[22px] bg-ink p-6 ring-1 ring-white/8">
                <p className="tc">2 · join the room</p>
                <p className="text-[17px] leading-relaxed">Open Lamma, press Join a room, and paste the invite.</p>
                <CopyInvite code={code} />
              </div>
            </div>
            <p className="mx-auto mt-10 max-w-[56ch] text-center text-[14px] leading-relaxed text-dim">The room lives on your friends’ computers, not on this website. This page only shows the invite.</p>
          </main>
        </PageShell>
      </div>
    </div>
  );
}
