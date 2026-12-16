'use client';
import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import { KINDS, type Kind } from '@/lib/faces';
import { REPO_URL } from '@/lib/site';
import { Face } from '../Face';
import { LogoMark } from '../Logo';
import { gsap, MQ, useGSAP } from './gsap';
import { DownloadGlyph } from './Hero';

// Two rows of friends in the cinema. null is the seat they kept for you.
const ROW_BACK: Kind[] = ['bear', 'sun', 'moon', 'soda', 'tv', 'shroom', 'spark', 'cactus'];
const ROW_FRONT: (Kind | null)[] = ['owl', 'cat', 'llama', 'cloud', null, 'penguin', 'ghost', 'wolf', 'sheep'];
const KEY = 'lamma-seat';

export function Seat({ href, label, meta }: { href: string; label: string; meta: string }) {
  const root = useRef<HTMLElement>(null);
  const [mine, setMine] = useState<Kind | null>(null);
  const [open, setOpen] = useState(false);
  const pickerRef = useRef<HTMLDivElement>(null);
  const seatRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    try { const k = localStorage.getItem(KEY) as Kind | null; if (k && KINDS.includes(k)) setMine(k); } catch {}
  }, []);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') { setOpen(false); seatRef.current?.focus(); } };
    const onDown = (e: PointerEvent) => { if (!pickerRef.current?.contains(e.target as Node) && !seatRef.current?.contains(e.target as Node)) setOpen(false); };
    window.addEventListener('keydown', onKey);
    window.addEventListener('pointerdown', onDown);
    pickerRef.current?.querySelector<HTMLButtonElement>('button')?.focus();
    return () => { window.removeEventListener('keydown', onKey); window.removeEventListener('pointerdown', onDown); };
  }, [open]);

  const choose = (k: Kind) => {
    setMine(k);
    setOpen(false);
    try { localStorage.setItem(KEY, k); } catch {}
    requestAnimationFrame(() => {
      gsap.fromTo('[data-mine]', { scale: 0.7, y: 12 }, { scale: 1, y: 0, duration: 0.55, ease: 'back.out(2.2)' });
      gsap.fromTo('[data-welcome]', { autoAlpha: 0, y: 8 }, { autoAlpha: 1, y: 0, duration: 0.4, ease: 'expo.out', delay: 0.15 });
      seatRef.current?.focus();
    });
  };

  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      // The lights come up as you walk in.
      gsap.fromTo('[data-hall]', { filter: 'brightness(.45) saturate(.8)' }, { filter: 'brightness(1) saturate(1)', ease: 'none', scrollTrigger: { trigger: root.current, start: 'top 85%', end: 'top 15%', scrub: true } });
      gsap.from('[data-friend]', { y: 30, autoAlpha: 0, duration: 0.7, ease: 'back.out(1.7)', stagger: { each: 0.035, from: 'center' }, scrollTrigger: { trigger: '[data-rows]', start: 'top 92%', once: true } });
      gsap.from('[data-screen-copy] > *', { y: 18, autoAlpha: 0, duration: 0.9, stagger: 0.08, scrollTrigger: { trigger: '[data-screen-copy]', start: 'top 80%', once: true } });
      gsap.to('[data-empty]', { boxShadow: '0 0 0 10px rgba(255,181,71,0), 0 0 40px rgba(255,181,71,.55)', repeat: -1, yoyo: true, duration: 1.4, ease: 'sine.inOut' });
    });
  }, { scope: root });

  const seat = (k: Kind | null, i: number, size: number) => k ? (
    <div key={i} data-friend className="flex flex-col items-center">
      <Face kind={k} mood={i % 3 === 0 ? 'laugh' : 'happy'} size={size} className="bob relative z-10 -mb-3" style={{ animationDelay: `${(i * 0.37) % 3}s` }} />
      <span className="h-[18px] rounded-t-[10px] bg-gradient-to-b from-[#5A2A3E] to-[#2B1420]" style={{ width: size * 1.05 }} />
    </div>
  ) : (
    <div key="you" className="relative flex flex-col items-center">
      <button
        ref={seatRef} type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-haspopup="dialog"
        aria-label={mine ? 'Change your face' : 'Take the empty seat: pick your face'}
        className="press relative z-10 -mb-3 flex items-center justify-center rounded-full"
        style={{ width: size, height: size }}
      >
        {mine
          ? <span data-mine className="inline-flex"><Face kind={mine} mood="love" size={size} /></span>
          : <span data-empty className="flex h-full w-full items-center justify-center rounded-full border-2 border-dashed border-amber bg-amber/10 text-[26px] font-light text-amber">+</span>}
      </button>
      <span className="h-[18px] rounded-t-[10px] bg-gradient-to-b from-[#8A5A2E] to-[#3A2414] ring-1 ring-amber/50" style={{ width: size * 1.05 }} />
      <span className="mt-2 rounded-full bg-amber px-2.5 py-0.5 text-[12px] font-semibold text-ink">you</span>

      {open && (
        <div ref={pickerRef} role="dialog" aria-label="Pick your face" className="absolute bottom-[calc(100%+12px)] left-1/2 z-40 w-[min(320px,86vw)] -translate-x-1/2 origin-bottom animate-[pop_180ms_cubic-bezier(.23,1,.32,1)] rounded-2xl border border-white/10 bg-ink/95 p-3 shadow-2xl backdrop-blur-xl">
          <p className="px-1 pb-2 text-[13px] text-mist">Pick who you are tonight</p>
          <div className="grid grid-cols-5 gap-1.5">
            {KINDS.map((k) => (
              <button key={k} type="button" onClick={() => choose(k)} aria-label={k} className="press flex aspect-square items-center justify-center rounded-xl hover:bg-white/8 focus-visible:bg-white/10">
                <Face kind={k} mood="happy" size={40} />
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );

  return (
    <section ref={root} id="seat" className="relative overflow-x-clip">
      <div className="relative">
        <div className="relative mx-auto aspect-[1527/647] w-full max-md:aspect-[4/5]">
          <img data-hall src="/b/8d10cc9870edd8a7ab1608da4f9c6242.webp" alt="A small cinema with a glowing screen and string lights" className="absolute inset-0 h-full w-full object-cover" loading="lazy" />
          <div className="pointer-events-none absolute inset-x-0 top-0 h-24 bg-gradient-to-b from-night to-transparent" />
          {/* What's on the screen. */}
          <div data-screen-copy className="absolute left-[32.5%] top-[13.6%] flex h-[40.2%] w-[35.2%] flex-col items-center justify-center gap-[5%] text-center text-ink max-md:left-[8%] max-md:top-[12%] max-md:h-auto max-md:w-[84%] max-md:gap-4 max-md:rounded-2xl max-md:bg-[#FFF3DC]/95 max-md:p-6">
            <p className="bubble border-0 bg-ink/90 text-[13px]"><Face kind="llama" mood="love" size={22} /><b className="text-amber">Hussam</b> {mine ? 'there you are. popcorn’s on me' : 'we saved you a seat'}</p>
            <h2 className="text-[clamp(28px,3.4vw,52px)] font-semibold leading-[.95] tracking-[-0.04em]">so what we watching</h2>
            <a href={href} className="press inline-flex h-12 items-center gap-2 rounded-full bg-ink px-6 text-[15px] font-semibold text-cream shadow-[0_10px_30px_-10px_rgba(0,0,0,.6)] hover:bg-[#241F2C]"><DownloadGlyph />{label}</a>
            <p className="font-mono text-[11px] text-[#5C5566]">{meta}</p>
          </div>
          <p data-welcome className="invisible absolute bottom-[3%] left-1/2 -translate-x-1/2 text-center text-[13px] text-mist opacity-0">Saved. Your seat stays yours on this browser.</p>
        </div>

        <div data-rows className="relative z-10 mx-auto -mt-[11%] flex max-w-[1100px] flex-col items-center gap-1 px-2 max-md:-mt-[30%] max-md:-mb-10 max-md:origin-top max-md:scale-[.62]">
          <div className="flex items-end justify-center gap-[clamp(4px,1.6vw,22px)] opacity-80">{ROW_BACK.map((k, i) => seat(k, i, 46))}</div>
          <div className="flex items-end justify-center gap-[clamp(4px,1.6vw,22px)]">{ROW_FRONT.map((k, i) => seat(k, i + 10, 58))}</div>
        </div>
      </div>

      <footer className="mx-auto mt-24 max-w-[1240px] border-t border-white/8 px-6 pb-14 pt-10 md:px-10">
        <div className="flex flex-wrap items-center justify-between gap-6">
          <Link href="/" className="flex items-center gap-2.5 font-semibold"><LogoMark size={26} color="#FFB547" /> Lamma Faraway</Link>
          <nav className="flex flex-wrap gap-6 text-[14px] text-mist">
            <Link href="/download" className="hover:text-cream">Download</Link>
            <a href={REPO_URL} className="hover:text-cream">Source code</a>
            <Link href="/terms" className="hover:text-cream">Terms</Link>
            <Link href="/terms#privacy" className="hover:text-cream">Privacy</Link>
          </nav>
        </div>
        <p className="mt-8 max-w-[80ch] text-[12px] leading-relaxed text-dim">
          Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB. Lamma doesn’t host or sell films: you watch your own files, and only share them with people you have the right to share them with.
        </p>
      </footer>
    </section>
  );
}
