'use client';
import Link from 'next/link';
import { useEffect, useState } from 'react';
import { REPO_URL } from '@/lib/site';
import { WakeCat } from './WakeCat';

// The page's one footer, and the designer's signature: the closing strip of hesoken.com with Lamma's links in it. Its layout, mono type,
// pixel icons, selection frames and sleeping cat are Hesoken's own; only the colours are Lamma's.
// Kept in step by hand with components/SiteFooter.tsx in the hesoken repo.

const HOME = 'https://hesoken.com';
// Hesoken's 12 × 12 pixel icons, as paths.
const PIXEL = {
  behance: 'M1 1h4v1h-4zM1 2h1v1h-1zM5 2h1v1h-1zM1 3h1v1h-1zM5 3h1v1h-1zM1 4h4v1h-4zM7 4h3v1h-3zM1 5h1v1h-1zM5 5h1v1h-1zM7 5h1v1h-1zM10 5h1v1h-1zM1 6h1v1h-1zM5 6h1v1h-1zM7 6h4v1h-4zM1 7h1v1h-1zM5 7h1v1h-1zM7 7h1v1h-1zM1 8h4v1h-4zM8 8h3v1h-3z',
  instagram: 'M2 1h8v1h-8zM1 2h1v1h-1zM10 2h1v1h-1zM1 3h1v1h-1zM8 3h1v1h-1zM10 3h1v1h-1zM1 4h1v1h-1zM5 4h2v1h-2zM10 4h1v1h-1zM1 5h1v1h-1zM4 5h1v1h-1zM7 5h1v1h-1zM10 5h1v1h-1zM1 6h1v1h-1zM4 6h1v1h-1zM7 6h1v1h-1zM10 6h1v1h-1zM1 7h1v1h-1zM5 7h2v1h-2zM10 7h1v1h-1zM1 8h1v1h-1zM10 8h1v1h-1zM2 9h8v1h-8z',
  linkedin: 'M1 1h10v1h-10zM1 2h1v1h-1zM3 2h8v1h-8zM1 3h10v1h-10zM1 4h1v1h-1zM3 4h1v1h-1zM7 4h4v1h-4zM1 5h1v1h-1zM3 5h1v1h-1zM5 5h2v1h-2zM8 5h3v1h-3zM1 6h1v1h-1zM3 6h1v1h-1zM5 6h2v1h-2zM8 6h3v1h-3zM1 7h1v1h-1zM3 7h1v1h-1zM5 7h2v1h-2zM8 7h3v1h-3zM1 8h1v1h-1zM3 8h1v1h-1zM5 8h2v1h-2zM8 8h3v1h-3zM1 9h10v1h-10z',
  up: 'M4 2h4v1h-4zM3 3h6v1h-6zM2 4h2v1h-2zM5 4h2v1h-2zM8 4h2v1h-2zM5 5h2v1h-2zM5 6h2v1h-2zM5 7h2v1h-2zM5 8h2v1h-2zM5 9h2v1h-2zM5 10h2v1h-2z',
};
const SOCIALS = [
  { label: 'Behance', icon: 'behance', url: 'https://www.behance.net/hesoken' },
  { label: 'Instagram', icon: 'instagram', url: 'https://www.instagram.com/hesoken.design/' },
  { label: 'LinkedIn', icon: 'linkedin', url: 'https://www.linkedin.com/in/houssemkechid/' },
] as const;

const Icon = ({ name }: { name: keyof typeof PIXEL }) => (
  <svg width="18" height="18" viewBox="0 0 12 12" fill="currentColor" shapeRendering="crispEdges" aria-hidden="true"><path d={PIXEL[name]} /></svg>
);
/** The four corner handles of Hesoken's selection frame. */
const Handles = () => <><i /><i /><i /><i /></>;

/** The time where Hussam is. Only in the browser, so the server's markup never disagrees. */
function LocalTime() {
  const [time, setTime] = useState('');
  useEffect(() => {
    const fmt = new Intl.DateTimeFormat('en', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: 'Asia/Kuala_Lumpur' });
    const tick = () => setTime(fmt.format(new Date()));
    tick();
    const id = setInterval(tick, 30_000);
    return () => clearInterval(id);
  }, []);
  return time ? <span className="hesoken-dot">{time}, my time</span> : null;
}

export function HesokenFooter() {
  return (
    <footer className="hesoken">
      <WakeCat className="hesoken-cat" label="Wake the cat" />
      <div className="hesoken-row">
        <a href={HOME} target="_blank" rel="noopener" className="hesoken-mark hesoken-frame" aria-label="Hesoken Design (opens in a new tab)">
          <Handles /><img src="/hesoken/wordmark.svg" alt="" width={139} height={32} />
        </a>
        <span>© {new Date().getFullYear()}</span>
        <span className="hesoken-dot">Based in Malaysia</span>
        <LocalTime />
        <a href={HOME} target="_blank" rel="noopener" className="hesoken-site">hesoken.com</a>
        <span className="hesoken-socials">
          {SOCIALS.map((s) => <a key={s.label} href={s.url} target="_blank" rel="noopener" className="hesoken-frame" aria-label={`Hesoken on ${s.label} (opens in a new tab)`}><Handles /><Icon name={s.icon} /></a>)}
        </span>
        <a href="#top" className="hesoken-top hesoken-frame"><Handles />Back to top <Icon name="up" /></a>
      </div>
      <div className="hesoken-row hesoken-fine">
        <nav aria-label="Lamma" className="hesoken-links">
          <Link href="/download">Download</Link>
          <Link href="/party">Party guide</Link>
          <a href={REPO_URL}>Source code</a>
          <Link href="/terms">Terms</Link>
          <Link href="/terms#privacy">Privacy</Link>
        </nav>
        <p>Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB. Lamma doesn’t host or sell films: you watch your own files, and only share them with people you have the right to share them with.</p>
      </div>
    </footer>
  );
}
