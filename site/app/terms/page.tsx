import type { Metadata } from 'next';
import { PageShell } from '@/components/PageShell';
import { REPO_URL } from '@/lib/site';

export const metadata: Metadata = { title: 'Terms', description: 'The short version of how Lamma works and what it asks of you.' };

const link = 'text-cream underline decoration-white/30 underline-offset-4 hover:decoration-amber';
const I = ({ d, extra }: { d: string; extra?: React.ReactNode }) => (
  <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={d} />{extra}</svg>
);

const CARDS: { id: string; title: string; tint: string; icon: React.ReactNode; body: React.ReactNode }[] = [
  { id: 'free', title: 'Free, made by friends', tint: '#FFB547', icon: <I d="M4 6h16v12H4zM9 6v12M15 6v12M4 10h5M4 14h5M15 10h5M15 14h5" />,
    body: <>Lamma is free and open source. It’s a personal project, not a company and not a streaming service.</> },
  { id: 'files', title: 'Your files', tint: '#FF7A93', icon: <I d="M5 4h4v16H5zM10.5 4h4v16h-4zM16.5 6.5l3-.8 3 12.3-3 .8z" />,
    body: <>Lamma doesn’t host or sell films. Play and share only files you have the right to. What you play or send is up to you, and your responsibility.</> },
  { id: 'rooms', title: 'Your rooms', tint: '#B9A2FF', icon: <I d="M5 20a7 7 0 0 1 14 0" extra={<circle cx="12" cy="8" r="4" />} />,
    body: <>Anyone with your invite link can join, so share it with people you trust. Be kind in chat.</> },
  { id: 'privacy', title: 'Privacy', tint: '#5FE0B0', icon: <I d="M6 11h12v9H6zM8.5 11V7.500a3.5 3.5 0 0 1 7 0V11" />,
    body: <>No accounts and no tracking, and this website uses no cookies or analytics. Rooms connect your computers directly; when they can’t, encrypted traffic passes through a relay. Chat and watch history stay on your own devices. An invite link carries the host’s name and the film’s title so its preview can show them; the website doesn’t keep them. The app asks this website now and then whether there’s a new version, which you can switch off. Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</> },
  { id: 'code', title: 'Open source', tint: '#7CC4FF', icon: <I d="M8.5 11.200l7-3.900M8.5 12.800l7 3.9" extra={<><circle cx="6" cy="12" r="2.6" /><circle cx="18" cy="6" r="2.6" /><circle cx="18" cy="18" r="2.6" /></>} />,
    body: <>The code is shared under the <a className={link} href={`${REPO_URL}/blob/main/LICENSE`}>GNU GPL, version 3</a> or later, which says how you can use, change and share it. Lamma’s name, characters and pictures aren’t part of that: they stay Hussam’s.</> },
  { id: 'guarantees', title: 'No guarantees', tint: '#FFE07A', icon: <I d="M4 7h10M18 7h2M4 12h4M12 12h8M4 17h12M20 17h0" extra={<><circle cx="16" cy="7" r="2" /><circle cx="10" cy="12" r="2" /><circle cx="18" cy="17" r="2" /></>} />,
    body: <>Lamma comes as it is. It can have bugs or lose sync. As far as the law allows, its makers aren’t responsible for losses from using it, or for what people do in rooms.</> },
  { id: 'age', title: 'Age', tint: '#C9B5FF', icon: <I d="M5 20a7 7 0 0 1 14 0M12 12v0" extra={<circle cx="12" cy="8" r="4" />} />,
    body: <>You need to be 13 or older, or the age your country requires, if that’s higher.</> },
  { id: 'contact', title: 'Changes and contact', tint: '#F2EBDD', icon: <I d="M3.5 12a8.5 8.5 0 1 0 2.7-6.200M3.5 4.500v4h4M12 7.500V12l3 2" />,
    body: <>These terms may change; the date above shows the latest. Using Lamma after a change means you accept it. Questions or takedown requests: <a className={link} href="mailto:contact@hesoken.com">contact@hesoken.com</a>.</> },
];

export default function Terms() {
  return (
    <PageShell>
      <main className="col pt-8 md:pt-14">
        <h1 className="rise-in text-[clamp(56px,9vw,120px)] font-semibold leading-[.92] tracking-[-0.05em]">Terms</h1>
        <p className="rise-in mt-5 max-w-[46ch] text-[18px] leading-relaxed text-mist" style={{ ['--i' as string]: 1 }}>The short version of how Lamma works and what it asks of you.</p>
        <p className="rise-in tc mt-3" style={{ ['--i' as string]: 2 }}>Updated 26 December 2026</p>
        <div className="mt-12 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {CARDS.map((c, i) => (
            <section key={c.id} id={c.id} className="rise-in scroll-mt-8 rounded-[24px] bg-ink p-6 ring-1 ring-white/8 transition-[box-shadow,transform] duration-200 hover:-translate-y-0.5 hover:ring-white/20" style={{ ['--i' as string]: i + 3 }}>
              <span className="flex h-14 w-14 items-center justify-center rounded-2xl" style={{ background: `${c.tint}22`, color: c.tint }}>{c.icon}</span>
              <h2 className="mt-5 text-[21px] font-semibold tracking-tight">{c.title}</h2>
              <p className="mt-2.5 text-[15.5px] leading-[1.6] text-mist">{c.body}</p>
            </section>
          ))}
        </div>
      </main>
    </PageShell>
  );
}
