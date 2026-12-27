import type { Metadata } from 'next';
import Link from 'next/link';
import { PageShell } from '@/components/PageShell';

export const metadata: Metadata = { title: 'Lost the signal' };

export default function NotFound() {
  return (
    <PageShell>
      <main className="lost">
        <div className="lost-words">
          <h1 className="rise-in" style={{ ['--i' as string]: 2 }}>Lost the signal</h1>
          <p className="rise-in" style={{ ['--i' as string]: 4 }}>This page isn’t on any channel. The link may be old, or a letter went missing.</p>
          <div className="rise-in" style={{ ['--i' as string]: 6 }}>
            <Link href="/" className="press btn-amber inline-flex h-[54px] items-center gap-2.5 rounded-full px-7 text-[17px] font-semibold">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M20 12H4M10 6l-6 6 6 6" /></svg>
              Go home
            </Link>
          </div>
        </div>
        <picture>
          <source media="(max-width: 859px) and (max-aspect-ratio: 4/3)" srcSet="/art/the-llama-and-the-cable-phone.webp" width={1440} height={2560} />
          <img className="lost-art" src="/art/the-llama-and-the-cable-1600.webp" srcSet="/art/the-llama-and-the-cable-1600.webp 1600w, /art/the-llama-and-the-cable-2560.webp 2560w, /art/the-llama-and-the-cable-3840.webp 3840w" sizes="100vw" width={3840} height={2160} alt="A llama trips over the television’s cable and pulls the plug out." draggable={false} />
        </picture>
      </main>
    </PageShell>
  );
}
