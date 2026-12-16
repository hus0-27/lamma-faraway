import type { Metadata } from 'next';
import { PageShell } from '@/components/PageShell';

export const metadata: Metadata = { title: 'Terms and privacy', description: 'The short version of how Lamma works and what it asks of you.' };

// [Brackets] are still to be filled in by Lamma's makers.
const Fill = ({ children }: { children: React.ReactNode }) => <mark className="rounded bg-amber/15 px-1 text-amber">{children}</mark>;

const SECTIONS: { id: string; title: string; body: React.ReactNode }[] = [
  { id: 'free', title: 'Free, made by friends', body: <>Lamma is free. It’s a personal project, not a company and not a streaming service.</> },
  { id: 'files', title: 'Your files', body: <>Lamma doesn’t host or sell films. Play and share only files you have the right to. What you play or send is up to you, and your responsibility.</> },
  { id: 'rooms', title: 'Your rooms', body: <>Anyone with your invite can join, so share it with people you trust. Be kind in chat.</> },
  { id: 'privacy', title: 'Privacy', body: <>No accounts and no tracking, and this website uses no cookies or analytics. Rooms connect your computers directly; when they can’t, encrypted traffic passes through a relay server. Chat and watch history stay on your own devices. An invite link carries the host’s name and the film’s title so the preview can show them; the website doesn’t keep them. Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</> },
  { id: 'code', title: 'Open source', body: <>The code is shared under the <Fill>[LICENSE NAME]</Fill> licence, which says how you can use, change and share it.</> },
  { id: 'guarantees', title: 'No guarantees', body: <>Lamma comes as it is. It can have bugs or lose sync. As far as the law allows, its makers aren’t responsible for losses from using it, or for what people do in rooms.</> },
  { id: 'age', title: 'Age', body: <>You need to be <Fill>[MINIMUM AGE]</Fill> or older, or the age your country requires, if that’s higher.</> },
  { id: 'contact', title: 'Changes and contact', body: <>These terms may change; the date above shows the latest. Using Lamma after a change means you accept it. Questions or takedown requests: <Fill>[YOUR EMAIL]</Fill>.</> },
];

export default function Terms() {
  return (
    <PageShell>
      <main className="mx-auto max-w-[1200px] px-6 pt-10 md:px-10 md:pt-16">
        <h1 className="text-[clamp(44px,7vw,96px)] font-semibold leading-[.95] tracking-[-0.045em]">Terms, in plain words</h1>
        <p className="mt-5 max-w-[52ch] text-[18px] leading-relaxed text-mist">The short version of how Lamma works and what it asks of you.</p>
        <p className="tc mt-3">Updated 16 December 2026</p>
        <div className="mt-14 grid gap-12 border-t border-white/8 pt-12 md:grid-cols-[220px_1fr]">
          <nav aria-label="On this page" className="hidden md:block">
            <ul className="sticky top-8 space-y-2.5 text-[14px] text-mist">{SECTIONS.map((s) => <li key={s.id}><a href={`#${s.id}`} className="hover:text-cream">{s.title}</a></li>)}</ul>
          </nav>
          <div className="max-w-[64ch] space-y-10">
            {SECTIONS.map((s) => (
              <section key={s.id} id={s.id} className="scroll-mt-8">
                <h2 className="text-[24px] font-semibold tracking-tight">{s.title}</h2>
                <p className="mt-3 text-[17px] leading-[1.65] text-mist">{s.body}</p>
              </section>
            ))}
          </div>
        </div>
      </main>
    </PageShell>
  );
}
