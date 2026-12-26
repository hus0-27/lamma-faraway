import type { Metadata } from 'next';
import Link from 'next/link';
import { LostSet } from '@/components/lost/LostSet';
import { PageShell } from '@/components/PageShell';

export const metadata: Metadata = { title: 'Lost the signal' };

export default function NotFound() {
  return (
    <PageShell>
      <main className="lost">
        <LostSet />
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
      </main>
    </PageShell>
  );
}
