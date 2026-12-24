'use client';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { CAST, type Who } from '@/lib/faces';
import { FILM, hms } from '@/lib/site';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { SectionHead } from './SectionHead';

const FILM_IMG = '/art/still.webp';
// The party lights: 37 bulbs hanging on a curve.
const BULBS = Array.from({ length: 37 }, (_, i) => { const t = i / 36; return { x: 1440 * t, y: (1 - t) * (1 - t) * 24 + 2 * (1 - t) * t * 132 + t * t * 24 }; });
const START = 41 * 60 + 12;

function Screen({ className = '', portrait = false }: { className?: string; portrait?: boolean }) {
  const bar = (
    <div className={portrait ? 'flex items-center gap-2 px-2.5 pt-2' : 'absolute inset-x-2 bottom-2 flex items-center gap-2'}>
      <span data-sync className="tc rounded bg-black/55 px-1.5 py-0.5 text-[10px] text-cream">{hms(START)}</span>
      <span className="h-[3px] flex-1 overflow-hidden rounded-full bg-white/25"><span data-sync-bar className="block h-full origin-left rounded-full bg-amber" style={{ transform: `scaleX(${START / FILM.length})` }} /></span>
    </div>
  );
  return (
    <div className={`relative overflow-hidden bg-black ${portrait ? 'flex flex-col justify-center' : ''} ${className}`}>
      {portrait
        ? <><img src={FILM_IMG} alt="" className="aspect-video w-full object-cover" loading="lazy" />{bar}</>
        : <><img src={FILM_IMG} alt="" className="absolute inset-0 h-full w-full object-cover" loading="lazy" />{bar}</>}
      <div data-paused className="absolute inset-0 flex items-center justify-center bg-black/45 opacity-0 transition-opacity duration-150">
        <span className="flex h-11 w-11 items-center justify-center rounded-full bg-cream/90 text-ink"><svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg></span>
      </div>
    </div>
  );
}

// The scene shrinks with the window; the names grow back by `grow` to stay readable. On phones the name is enough.
function Tag({ who, grow, className = '', children }: { who: Who; grow: number; className?: string; children?: ReactNode }) {
  const c = CAST[who];
  return (
    <div className={`absolute ${className}`} style={{ transform: `scale(${grow})` }}>
      <p data-tag className="bubble bubble-light">
        <Face kind={c.kind} size={36} /><b>{c.name}</b><span className="text-[#6A6375] max-md:hidden">{c.device} · {c.city}</span>
      </p>
      {children}
    </div>
  );
}

export function Devices({ android }: { android: boolean }) {
  const root = useRef<HTMLElement>(null);
  const fitRef = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  const grow = Math.max(1, 0.8 / scale); // 12 px at the smallest
  const [playing, setPlaying] = useState(true);
  const playingRef = useRef(true);

  // Fit the 1100 px composition into whatever width there is.
  useEffect(() => {
    const el = fitRef.current!;
    const ro = new ResizeObserver(() => setScale(Math.min(1, el.clientWidth / 1100)));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  // The scene's height follows its scale, so everything below it has moved: measure again.
  useEffect(() => { const id = requestAnimationFrame(() => ScrollTrigger.refresh()); return () => cancelAnimationFrame(id); }, [scale]);

  // One clock for every screen: that is the whole point.
  useEffect(() => {
    let t = START, last = performance.now(), raf = 0, visible = false;
    const els = root.current!.querySelectorAll<HTMLElement>('[data-sync]');
    const bars = root.current!.querySelectorAll<HTMLElement>('[data-sync-bar]');

    const io = new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) { last = performance.now(); raf = requestAnimationFrame(tick); } else cancelAnimationFrame(raf); });

    function tick(now: number) {
      if (playingRef.current) t += (now - last) / 1000;
      last = now;
      const text = hms(t), k = `scaleX(${(t / FILM.length).toFixed(4)})`;
      els.forEach((e) => { if (e.textContent !== text) e.textContent = text; });
      bars.forEach((b) => { b.style.transform = k; });

      if (visible) raf = requestAnimationFrame(tick);
    }
    io.observe(root.current!);
    return () => { io.disconnect(); cancelAnimationFrame(raf); };
  }, []);

  const toggle = () => {
    const next = !playingRef.current;
    playingRef.current = next;
    setPlaying(next);
    root.current!.querySelectorAll<HTMLElement>('[data-paused]').forEach((p) => { p.style.opacity = next ? '0' : '1'; });
  };

  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      const tl = gsap.timeline({ scrollTrigger: { trigger: '[data-devices]', start: 'top 75%', once: true } });
      tl.from('[data-device]', { y: 70, autoAlpha: 0, scale: 0.94, duration: 1.1, stagger: 0.11, ease: 'expo.out' })
        .from('[data-tag]', { y: 10, autoAlpha: 0, scale: 0.96, duration: 0.45, stagger: 0.08, ease: 'back.out(1.6)' }, 0.6);
      // A slow drift as you pass, so the screens sit at different depths.
      gsap.utils.toArray<HTMLElement>('[data-device]').forEach((d, i) => {
        gsap.to(d, { yPercent: [-6, 4, -2, 8][i], ease: 'none', scrollTrigger: { trigger: '[data-devices]', start: 'top bottom', end: 'bottom top', scrub: true } });
      });
    });
  }, { scope: root });

  return (
    <section ref={root} className="relative pt-[16vh] overflow-x-clip">
      <SectionHead n="03" kicker="any screen" title="Everyone on their own screen, on the same second.">
        A MacBook in Kuala Lumpur, an old PC in Constantine, a phone in Montréal. Lamma keeps every picture on the same frame, and one pause pauses everyone.
      </SectionHead>

      <div className="relative mt-14">
        {/* The table the screens stand on: a cream floor that fades into dusk below. */}
        <div aria-hidden="true" className="absolute inset-x-0 bottom-0 top-[38%] rounded-t-[clamp(28px,5vw,64px)] bg-cream" />
      <div ref={fitRef} data-devices className="relative z-10 mx-auto w-full max-w-[1240px] px-4 md:px-10" style={{ height: 620 * scale }}>
        <div className="absolute left-1/2 top-0 h-[620px] w-[1100px] origin-top" style={{ transform: `translateX(-50%) scale(${scale})` }}>
          {/* Windows PC monitor, at the back */}
          <div data-device className="absolute left-[520px] top-[10px]">
            <div className="rounded-[14px] bg-[#1F1C26] p-2.5 shadow-[0_40px_80px_-30px_rgba(0,0,0,.9)] ring-1 ring-white/10"><Screen className="h-[268px] w-[460px] rounded-[6px]" /></div>
            <div className="mx-auto h-12 w-16 bg-gradient-to-b from-[#2A2632] to-[#1A1720]" />
            <div className="mx-auto h-2.5 w-40 rounded-full bg-[#2A2632]" />
            <Tag who="yacine" grow={grow} className="-top-4 right-4 origin-bottom-right" />
          </div>
          {/* MacBook, in front */}
          <div data-device className="absolute left-[150px] top-[160px] z-10">
            <div className="rounded-t-[16px] bg-[#2B2833] p-3 pb-4 ring-1 ring-white/10"><Screen className="h-[290px] w-[468px] rounded-[6px]" /></div>
            <div className="relative -mx-10 h-4 rounded-b-[14px] bg-gradient-to-b from-[#3A3644] to-[#24212B] shadow-[0_40px_60px_-20px_rgba(0,0,0,.9)]"><div className="mx-auto h-1.5 w-24 rounded-b-lg bg-[#1A1720]" /></div>
            <Tag who="hussam" grow={grow} className="left-[200px] top-full mt-3 origin-top-left md:left-16" />
          </div>
          {/* Android tablet */}
          <div data-device className="absolute left-[700px] top-[320px] z-20">
            <div className="rounded-[18px] bg-[#1F1C26] p-2.5 shadow-[0_40px_80px_-30px_rgba(0,0,0,.9)] ring-1 ring-white/10"><Screen className="h-[200px] w-[310px] rounded-[10px]" /></div>
            <Tag who="amine" grow={grow} className="right-0 top-full mt-1 origin-top-right">
              {!android && <p className="mt-2 pr-4 text-right font-mono text-[12px] text-[#4A4553]">Android soon</p>}
            </Tag>
          </div>
          {/* Android phone */}
          <div data-device className="absolute left-[30px] top-[250px] z-30">
            <div className="rounded-[28px] bg-[#1F1C26] p-2 shadow-[0_40px_80px_-30px_rgba(0,0,0,.9)] ring-1 ring-white/10"><Screen portrait className="h-[300px] w-[146px] rounded-[22px]" /></div>
            <Tag who="rania" grow={grow} className="left-0 top-full mt-1 origin-top-left" />
          </div>
        </div>
      </div>


        <div className="col relative z-10 flex flex-col items-start gap-3 pb-16 pt-16 md:pt-20">
          <p className="bubble"><Face kind="cloud" size={36} /><b style={{ color: CAST.rania.ink }}>Rania</b> wait, I’m on my phone</p>
          <p className="bubble"><Face kind="cat" size={36} /><b style={{ color: CAST.yacine.ink }}>Yacine</b> old PC, still works</p>
          <div className="mt-6 flex flex-wrap items-center gap-4">
            <button type="button" onClick={toggle} className="press inline-flex h-12 items-center gap-2.5 rounded-full bg-ink px-5 text-[15px] font-semibold text-cream hover:bg-[#241F2C]" aria-pressed={!playing}>
              {playing
                ? <><svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg> Pause for everyone</>
                : <><svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15l13-7.5z" /></svg> Play for everyone</>}
            </button>
            <span className="flex items-center gap-2 font-mono text-[12px] text-[#4A4553]"><span className={`h-2.5 w-2.5 rounded-full ${playing ? 'bg-[#1FA97A]' : 'bg-[#C77A12]'}`} />{playing ? 'in sync' : 'paused together'}</span>
          </div>
        </div>
      </div>

      {/* Dusk, with a string of party lights. */}
      <div aria-hidden="true" className="relative h-[clamp(220px,26vw,360px)] bg-[linear-gradient(180deg,#F2EBDD_0%,#E8C9B0_16%,#B98792_36%,#5A4060_62%,#1B1622_86%,#0E0D12_100%)]">
        <svg viewBox="0 0 1440 170" preserveAspectRatio="none" className="absolute inset-x-0 top-[30%] h-[46%] w-full overflow-visible">
          <path d="M0 24 Q 720 240 1440 24" fill="none" stroke="rgba(22,19,28,.55)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
        </svg>
        <div className="absolute inset-x-0 top-[30%] h-[46%]">
          {BULBS.map((b, i) => (
            <span key={i} className="party-bulb absolute h-[7px] w-[7px] -translate-x-1/2 rounded-full" style={{ left: `${(b.x / 1440) * 100}%`, top: `${(b.y / 170) * 100}%`, animationDelay: `${(i * 0.37) % 3}s` }} />
          ))}
        </div>
      </div>
    </section>
  );
}
