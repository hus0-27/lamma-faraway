import Link from 'next/link';
import { REPO_URL } from '@/lib/site';
import { LogoMark } from './Logo';

/** Header and footer for the quieter pages (download, terms, invite). */
export function PageShell({ children, cta = true }: { children: React.ReactNode; cta?: boolean }) {
  return (
    <div className="min-h-screen">
      <header className="relative z-20 mx-auto flex h-20 max-w-[1200px] items-center justify-between px-[clamp(20px,4vw,48px)]">
        <Link href="/" prefetch={false} className="tap flex items-center gap-2.5 text-[18px] font-semibold tracking-tight"><LogoMark size={30} color="#FFB547" /> Lamma</Link>
        <nav className="flex items-center gap-1 text-[14px] font-medium text-mist">
          <Link href="/party" className="tap press rounded-full px-3.5 py-2.5 hover:text-cream">Party guide</Link>
          <Link href="/terms" className="tap press hidden rounded-full px-3.5 py-2.5 hover:text-cream sm:block">Terms</Link>
          {cta && <Link href="/download" className="tap press btn-amber ml-1 rounded-full px-4 py-2.5 text-[14px] font-semibold">Download</Link>}
        </nav>
      </header>
      {children}
      <footer className="mx-auto mt-24 max-w-[1200px] border-t border-white/8 px-[clamp(20px,4vw,48px)] pb-12 pt-5">
        <nav className="flex flex-wrap gap-x-6 text-[14px] text-mist [&>a]:inline-flex [&>a]:min-h-[44px] [&>a]:min-w-[44px] [&>a]:items-center">
          <Link href="/" className="hover:text-cream">Home</Link>
          <Link href="/download" className="hover:text-cream">Download</Link>
          <Link href="/party" className="hover:text-cream">Party guide</Link>
          <a href={REPO_URL} className="hover:text-cream">Source code</a>
          <Link href="/terms" className="hover:text-cream">Terms and privacy</Link>
        </nav>
        <p className="mt-3 max-w-[80ch] text-[12px] leading-relaxed text-dim">Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
      </footer>
    </div>
  );
}
