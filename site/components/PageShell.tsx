import Link from 'next/link';
import { REPO_URL } from '@/lib/site';
import { LogoMark } from './Logo';

/** Header and footer for the quieter pages (download, terms, invite). */
export function PageShell({ children, back = true }: { children: React.ReactNode; back?: boolean }) {
  return (
    <div className="min-h-screen">
      <header className="mx-auto flex h-20 max-w-[1200px] items-center justify-between px-6 md:px-10">
        <Link href="/" className="flex items-center gap-2.5 text-[17px] font-semibold tracking-tight"><LogoMark size={28} color="#FFB547" /> Lamma</Link>
        {back && <Link href="/" className="press rounded-full px-3 py-2 text-[14px] font-medium text-mist hover:text-cream">Back to the film</Link>}
      </header>
      {children}
      <footer className="mx-auto mt-24 max-w-[1200px] border-t border-white/8 px-6 pb-12 pt-8 md:px-10">
        <nav className="flex flex-wrap gap-6 text-[14px] text-mist">
          <Link href="/" className="hover:text-cream">Home</Link>
          <Link href="/download" className="hover:text-cream">Download</Link>
          <a href={REPO_URL} className="hover:text-cream">Source code</a>
          <Link href="/terms" className="hover:text-cream">Terms and privacy</Link>
        </nav>
        <p className="mt-6 max-w-[80ch] text-[12px] leading-relaxed text-dim">Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
      </footer>
    </div>
  );
}
