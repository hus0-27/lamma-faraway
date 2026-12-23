'use client';
import Link from 'next/link';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { KINDS, type Kind } from '@/lib/faces';
import { REPO_URL } from '@/lib/site';
import { Face, faceSrc } from '../Face';
import { LogoMark } from '../Logo';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { DownloadGlyph } from './Hero';

// The ending: a small cinema, seen from the back row. Everyone faces the screen (so you see
// the backs of their heads), there is one empty seat for the visitor, and on the screen the
// room is voting on next Friday's film. The friends leave it too close to call: the
// visitor's vote decides it.

type Voter = Kind | 'you';
const ROW_BACK: Kind[] = ['bear', 'sun', 'moon', 'soda', 'tv', 'shroom', 'spark', 'cactus'];
const ROW_FRONT: (Kind | null)[] = ['owl', 'cat', 'llama', 'cloud', null, 'penguin', 'ghost', 'wolf', 'sheep'];

const OPTIONS = [
  { id: 'neon', title: 'Neon Rain', src: 'c86314285cb66e8bdfe0920f87b4460f' },
  { id: 'haunt', title: 'Haunt Hill', src: 'ccda6cee9369c8f28528a31acf1c00be' },
  { id: 'caravan', title: 'Caravan', src: '7fa759e5fb25bdc4d3d1efa5df7b6b73' },
] as const;
// The order the friends vote in, and what for. It ends 5 / 5 / 4.
const FIRST: [Kind, number][] = [
  ['cat', 0], ['ghost', 1], ['llama', 2], ['penguin', 0], ['owl', 1], ['sun', 2], ['soda', 0],
  ['moon', 1], ['cactus', 2], ['tv', 0], ['shroom', 1], ['sheep', 2], ['spark', 0], ['wolf', 1],
];
// These two wait to see what the visitor picks, and go with it.
const LATE: Kind[] = ['cloud', 'bear'];
const TOTAL = FIRST.length + LATE.length + 1;
const KEY = 'lamma-seat';
type Phase = 'idle' | 'voting' | 'tie' | 'deciding' | 'decided';

const tally = (list: [Voter, number][]) => OPTIONS.map((_, i) => list.filter(([, o]) => o === i).map(([v]) => v));

export function Seat({ href, label, meta }: { href: string; label: string; meta: string }) {
  const root = useRef<HTMLElement>(null);
  const [mine, setMine] = useState<Kind | null>(null);
  const [facing, setFacing] = useState(false); // just picked: looks at you for a moment, then turns to the screen
  const [open, setOpen] = useState(false);
  const [cast, setCast] = useState<[Voter, number][]>([]);
  const [phase, setPhase] = useState<Phase>('idle');
  const [pick, setPick] = useState<number | null>(null);
  const pickerRef = useRef<HTMLDivElement>(null);
  const seatRef = useRef<HTMLButtonElement>(null);
  const timers = useRef<ReturnType<typeof setTimeout>[]>([]);
  const flown = useRef(new Set<Voter>());
  const still = useRef(false);
  const begun = useRef(false);

  const later = (fn: () => void, ms: number) => { timers.current.push(setTimeout(fn, ms)); };
  const clearTimers = () => { timers.current.forEach(clearTimeout); timers.current = []; };

  useEffect(() => {
    still.current = window.matchMedia(MQ.still).matches;
    try { const k = localStorage.getItem(KEY) as Kind | null; if (k && KINDS.includes(k)) setMine(k); } catch {}
    return clearTimers;
  }, []);

  // The face picker closes on Escape or a press outside it.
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
    for (const m of ['love', 'blank'] as const) new Image().src = faceSrc(k, m); // both looks ready before the face turns round
    setMine(k);
    setOpen(false);
    setFacing(true);
    setTimeout(() => setFacing(false), 1500);
    try { localStorage.setItem(KEY, k); } catch {}
    requestAnimationFrame(() => {
      if (!still.current) gsap.fromTo('[data-mine]', { scale: 0.7, y: 12 }, { scale: 1, y: 0, duration: 0.55, ease: 'back.out(2.2)' });
      seatRef.current?.focus();
    });
  };

  // The friends vote one by one, and stop at a near tie.
  const begin = () => {
    if (begun.current) return;
    begun.current = true;
    if (still.current) {
      FIRST.forEach(([v]) => flown.current.add(v));
      setCast(FIRST);
      setPhase('tie');
      return;
    }
    setPhase('voting');
    FIRST.forEach((one, i) => later(() => setCast((c) => (c.some(([v]) => v === one[0]) ? c : [...c, one])), 500 + i * 250));
    later(() => setPhase((q) => (q === 'voting' ? 'tie' : q)), 500 + FIRST.length * 250 + 300);
  };

  // The visitor's vote: theirs lands, the two who were waiting follow, and that film wins.
  const vote = (option: number) => {
    if (phase === 'deciding' || phase === 'decided') return;
    begun.current = true;
    clearTimers();
    setPhase('deciding');
    setPick(option);
    setCast((c) => {
      const have = new Set(c.map(([v]) => v));
      return [...c, ...FIRST.filter(([v]) => !have.has(v)), ['you', option] as [Voter, number]];
    });
    const pace = still.current ? 0 : 1;
    LATE.forEach((k, i) => later(() => setCast((c) => [...c, [k, option]]), pace * (420 + i * 300)));
    later(() => setPhase('decided'), pace * 1700);
  };

  const again = () => {
    clearTimers();
    FIRST.forEach(([v]) => flown.current.add(v));
    LATE.forEach((v) => flown.current.delete(v));
    flown.current.delete('you');
    setCast(FIRST);
    setPick(null);
    setPhase('tie');
  };

  // Each new vote flies from its seat to the poster it chose.
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    let n = 0;
    for (const [voter] of cast) {
      if (flown.current.has(voter)) continue;
      flown.current.add(voter);
      if (still.current) continue;
      const token = el.querySelector<HTMLElement>(`[data-token="${voter}"]`);
      const seat = el.querySelector<HTMLElement>(`[data-seat="${voter}"]`);
      if (!token || !seat) continue;
      const a = seat.getBoundingClientRect(), b = token.getBoundingClientRect();
      gsap.from(token, {
        x: a.left + a.width / 2 - (b.left + b.width / 2), y: a.top + a.height / 2 - (b.top + b.height / 2),
        scale: 2.4, duration: 0.8, ease: 'power3.inOut', delay: n * 0.05, clearProps: 'transform',
      });
      gsap.fromTo(seat, { y: 0 }, { y: -7, duration: 0.14, ease: 'power2.out', yoyo: true, repeat: 1, delay: n * 0.05 });
      n++;
    }
  }, [cast]);

  useGSAP(() => {
    ScrollTrigger.create({ trigger: '[data-hall-wrap]', start: 'top 55%', once: true, onEnter: begin });
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      // The lights come up as you walk in.
      gsap.fromTo('[data-hall]', { filter: 'brightness(.45) saturate(.8)' }, { filter: 'brightness(1) saturate(1)', ease: 'none', scrollTrigger: { trigger: root.current, start: 'top 85%', end: 'top 15%', scrub: true } });
      gsap.from('[data-friend]', { y: 30, autoAlpha: 0, duration: 0.7, ease: 'back.out(1.7)', stagger: { each: 0.035, from: 'center' }, scrollTrigger: { trigger: '[data-rows]', start: 'top 95%', once: true } });
      gsap.to('[data-empty]', { boxShadow: '0 0 0 10px rgba(255,181,71,0), 0 0 40px rgba(255,181,71,.55)', repeat: -1, yoyo: true, duration: 1.4, ease: 'sine.inOut' });
    });
  }, { scope: root });

  const votes = tally(cast);
  const won = phase === 'decided' && pick !== null ? pick : null;
  const status =
    phase === 'idle' ? 'The room is voting' :
    phase === 'voting' ? `${cast.length} of ${TOTAL} have voted` :
    phase === 'tie' ? 'Too close to call. Your vote decides.' :
    'Counting…';

  const token = (v: Voter) => (
    <span key={v} data-token={v} className="relative -ml-[10px] inline-flex first:ml-0">
      {v === 'you'
        ? mine ? <Face kind={mine} mood="happy" size={22} className="rounded-full ring-2 ring-amber" /> : <span className="h-[22px] w-[22px] rounded-full bg-amber ring-2 ring-ink" />
        : <Face kind={v} mood="happy" size={22} />}
    </span>
  );

  // A seat from behind: the back of a head over the back of a chair.
  const seat = (k: Kind | null, size: number) => k ? (
    <div key={k} data-friend className="flex flex-col items-center">
      <span data-seat={k} className="relative z-0 -mb-[24%] inline-flex"><Face kind={k} mood="blank" size={size} /></span>
      <span className="relative z-10 rounded-t-[12px] bg-gradient-to-b from-[#6A3148] to-[#2B1420] shadow-[inset_0_1px_0_rgba(255,255,255,.12)]" style={{ width: size * 1.12, height: size * 0.5 }} />
    </div>
  ) : (
    <div key="you" className="relative flex flex-col items-center">
      {!mine && !open && <span className="absolute bottom-[calc(100%+14px)] left-1/2 z-30 -translate-x-1/2 max-md:hidden"><span className="bubble bubble-cream font-medium"><Face kind="llama" mood="love" size={36} />we saved you a seat</span></span>}
      <button
        ref={seatRef} type="button" data-seat="you" onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-haspopup="dialog"
        aria-label={mine ? 'Change your face' : 'Take the empty seat: pick your face'}
        className="press relative z-0 -mb-[24%] flex items-center justify-center rounded-full"
        style={{ width: size, height: size }}
      >
        {mine
          ? <span data-mine className="inline-flex"><Face kind={mine} mood={facing ? 'love' : 'blank'} size={size} /></span>
          : <span data-empty className="flex h-full w-full items-start justify-center rounded-full border-2 border-dashed border-amber bg-amber/10 pt-[6%] text-[24px] font-light leading-none text-amber">+</span>}
      </button>
      <span className="pointer-events-none relative z-10 rounded-t-[12px] bg-gradient-to-b from-[#B8792E] to-[#4A2D14] shadow-[inset_0_1px_0_rgba(255,255,255,.25)] ring-1 ring-amber/60" style={{ width: size * 1.12, height: size * 0.5 }} />
      <span className="pointer-events-none absolute -bottom-7 z-20 rounded-full bg-amber px-2.5 py-0.5 text-[12px] font-semibold text-ink">you</span>

      {open && (
        <div ref={pickerRef} role="dialog" aria-label="Pick your face" className="absolute bottom-[calc(100%+12px)] left-1/2 z-40 w-[min(320px,86vw)] origin-bottom -translate-x-1/2 animate-[pop_180ms_cubic-bezier(.23,1,.32,1)] max-md:scale-[1.9] md:max-lg:scale-[1.17] rounded-2xl border border-white/10 bg-ink/95 p-3 shadow-2xl backdrop-blur-xl">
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
      <div data-hall-wrap className="relative">
        <div className="relative mx-auto aspect-[4/5] w-full md:aspect-[16/11] lg:aspect-[1527/647]">
          <img data-hall src="/art/cinema.webp" alt="A small cinema with a glowing screen and string lights" className="absolute inset-0 h-full w-full object-cover" loading="lazy" />
          <div className="pointer-events-none absolute inset-x-0 top-0 h-24 bg-gradient-to-b from-night to-transparent" />

          {/* The cinema screen. On wide windows it is the painted screen itself; on small ones, a lit panel. */}
          <div className="absolute left-[6%] top-[9%] z-30 flex w-[88%] flex-col items-center gap-3 rounded-[22px] bg-[#FFF3DC] p-5 text-center text-ink shadow-[0_0_80px_rgba(255,220,160,.35)] md:left-[18%] md:w-[64%] lg:left-[32.5%] lg:top-[13.6%] lg:h-[40.2%] lg:w-[35.2%] lg:justify-center lg:gap-[clamp(4px,.7vw,12px)] lg:rounded-none lg:bg-transparent lg:p-[1vw] lg:shadow-none">
            <p className="font-mono text-[11px] uppercase tracking-[0.14em] text-[#7A6A55] lg:text-[clamp(9px,.75vw,12px)]">next friday</p>
            {won !== null ? (
              <div key="result" className="flex w-full animate-[rise_500ms_cubic-bezier(.23,1,.32,1)] items-center justify-center gap-[clamp(12px,1.6vw,28px)]">
                <img src={`/b/${OPTIONS[won].src}.webp`} alt={`Poster for ${OPTIONS[won].title}`} className="w-[96px] shrink-0 rounded-[10px] shadow-[0_0_0_3px_#FFB547,0_18px_40px_-12px_rgba(0,0,0,.5)] lg:w-[clamp(64px,7.4vw,140px)]" />
                <div className="flex min-w-0 flex-col items-start gap-[clamp(6px,.7vw,12px)] text-left">
                  <h2 className="text-[26px] font-semibold leading-[.98] tracking-[-0.035em] lg:text-[clamp(18px,2.2vw,40px)]">{OPTIONS[won].title} it is.</h2>
                  <p className="text-[13px] text-[#5C5566] lg:text-[clamp(10px,.9vw,15px)]">{votes[won].length} of {TOTAL} votes. Yours settled it.</p>
                  <a href={href} className="press inline-flex h-11 items-center gap-2 rounded-full bg-ink px-5 text-[14px] font-semibold text-cream shadow-[0_10px_30px_-10px_rgba(0,0,0,.6)] hover:bg-[#241F2C] lg:h-[clamp(34px,3vw,48px)] lg:px-[clamp(12px,1.4vw,24px)] lg:text-[clamp(11px,1vw,15px)]"><DownloadGlyph />{label}</a>
                  <button type="button" onClick={again} className="press text-[12px] font-medium text-[#5C5566] underline underline-offset-4 hover:text-ink lg:text-[clamp(10px,.8vw,13px)]">Vote again</button>
                </div>
              </div>
            ) : (
              <>
                <h2 className="text-[28px] font-semibold leading-[.98] tracking-[-0.04em] lg:text-[clamp(18px,2.3vw,42px)]">so what we watching</h2>
                <p aria-live="polite" className="text-[13px] font-medium text-[#5C5566] lg:text-[clamp(10px,.9vw,15px)]">{status}</p>
                <div className="mt-1 flex items-start justify-center gap-[clamp(10px,1.5vw,26px)]">
                  {OPTIONS.map((o, i) => (
                    <div key={o.id} className="flex flex-col items-center gap-1.5">
                      <button
                        type="button" onClick={() => vote(i)} disabled={phase === 'deciding'} aria-label={`Vote for ${o.title}`}
                        className={`press group relative w-[84px] overflow-hidden rounded-[10px] outline-offset-4 transition-[box-shadow,filter,transform] duration-300 lg:w-[clamp(52px,5.6vw,108px)] ${pick === i ? 'shadow-[0_0_0_3px_#FFB547,0_0_40px_rgba(255,181,71,.6)]' : pick !== null ? 'shadow-[0_14px_30px_-14px_rgba(0,0,0,.55)] brightness-75 saturate-50' : 'shadow-[0_14px_30px_-14px_rgba(0,0,0,.55)] hover:-translate-y-1 hover:shadow-[0_0_0_3px_#16131C,0_18px_34px_-14px_rgba(0,0,0,.6)]'}`}
                      >
                        <img src={`/b/${o.src}.webp`} alt="" className="aspect-[255/363] w-full object-cover" loading="lazy" />
                        <span className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 to-transparent px-1.5 pb-1 pt-5 text-[11px] font-semibold text-cream lg:text-[clamp(8px,.72vw,12px)]">{o.title}</span>
                      </button>
                      <div className="flex h-[24px] max-w-full items-center justify-center pl-[10px]">{votes[i].map(token)}</div>
                    </div>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>

        <div data-rows className={`relative ${open ? 'z-40' : 'z-10'} mx-auto -mt-[27%] flex max-w-[1100px] origin-top scale-[.52] flex-col items-center gap-2 px-2 max-md:-mb-10 md:-mt-[16%] md:scale-[.85] lg:-mt-[13%] lg:scale-100`}>
          <div className="flex items-end justify-center gap-[clamp(4px,1.4vw,20px)] brightness-[.8]">{ROW_BACK.map((k) => seat(k, 50))}</div>
          <div className="flex items-end justify-center gap-[clamp(4px,1.4vw,20px)]">{ROW_FRONT.map((k) => seat(k, 64))}</div>
        </div>

        {/* Always there, whether or not you vote. */}
        <div className="relative z-10 mx-auto mt-20 flex max-w-[1240px] flex-col items-center gap-3 px-6 text-center">
          <p className="max-w-[40ch] text-[clamp(18px,1.7vw,24px)] font-medium leading-snug text-cream">{mine ? 'Your seat’s saved. Bring the film.' : 'Take the empty seat, then bring your friends.'}</p>
          <a href={href} className="press btn-amber mt-2 inline-flex h-[54px] items-center gap-2.5 rounded-full px-7 text-[16px] font-semibold"><DownloadGlyph />{label}</a>
          <p className="tc">{meta}</p>
        </div>
      </div>

    </section>
  );
}

export function Footer() {
  return (
    <footer className="mx-auto mt-24 max-w-[1240px] border-t border-white/8 px-6 pb-40 pt-10 md:px-10">
        <div className="flex flex-wrap items-center justify-between gap-6">
          <Link href="/" className="flex items-center gap-2.5 font-semibold"><LogoMark size={28} color="#FFB547" /> Lamma Faraway</Link>
          <nav className="flex flex-wrap gap-6 text-[14px] text-mist">
            <Link href="/download" className="hover:text-cream">Download</Link>
            <Link href="/party" className="hover:text-cream">Party guide</Link>
            <a href={REPO_URL} className="hover:text-cream">Source code</a>
            <Link href="/terms" className="hover:text-cream">Terms</Link>
            <Link href="/terms#privacy" className="hover:text-cream">Privacy</Link>
          </nav>
        </div>
        <p className="mt-8 max-w-[80ch] text-[12px] leading-relaxed text-dim">
          Film details come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB. Lamma doesn’t host or sell films: you watch your own files, and only share them with people you have the right to share them with.
        </p>
    </footer>
  );
}
