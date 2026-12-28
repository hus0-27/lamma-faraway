'use client';
import { useRef } from 'react';
import { CAST } from '@/lib/faces';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { playhead } from './playhead';

// The painting is 1527 × 647: Hussam's hut on the left, Rania's cabin on the right.
const ARC = 'M150 468 C 430 60, 1120 40, 1414 486';
const SIZE = 2.1; // GB
// Where the story may rest when the scroll does, never with the film in the air: both have spoken · it has landed · checked
const RESTS = [0.2, 0.86, 1.02];
const PACE = 1 / 7; // the story below is written from 0 to 1; this gives it the evening's clock

export function Send() {
  const root = useRef<HTMLElement>(null);

  useGSAP(() => {
    const pct = root.current!.querySelector<HTMLElement>('[data-pct]')!;
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      const hold = ScrollTrigger.create({ trigger: root.current, start: 'top top', end: '+=170%', pin: '[data-pin]', anticipatePin: 1 });
      const tl = gsap.timeline({ defaults: { ease: 'none' } });
      const bubble = { autoAlpha: 1, y: 0, scale: 1, duration: 0.06, ease: 'back.out(1.6)' };
      const progress = { p: 0 };
      tl.fromTo('[data-say="rania"]', { autoAlpha: 0, y: 10, scale: 0.96 }, bubble, 0.04)
        .fromTo('[data-say="hussam"]', { autoAlpha: 0, y: 10, scale: 0.96 }, bubble, 0.13)
        .fromTo('[data-arc]', { drawSVG: '0%' }, { drawSVG: '100%', duration: 0.62 }, 0.22)
        .fromTo('[data-packet]', { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.03 }, 0.22)
        .to('[data-packet]', { motionPath: { path: '[data-arc-path]', align: '[data-arc-path]', alignOrigin: [0.5, 0.5], autoRotate: false }, duration: 0.62 }, 0.22)
        .to(progress, { p: 1, duration: 0.62, onUpdate: () => { pct.textContent = `${(progress.p * SIZE).toFixed(1)} of ${SIZE} GB · ${Math.round(progress.p * 100)}%`; } }, 0.22)
        .fromTo('[data-meter]', { scaleX: 0 }, { scaleX: 1, duration: 0.62 }, 0.22)
        .fromTo('[data-ring]', { drawSVG: '0%' }, { drawSVG: '100%', duration: 0.62 }, 0.22)
        .to('[data-packet]', { autoAlpha: 0, scale: 0.4, duration: 0.04 }, 0.84)
        .fromTo('[data-glow]', { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.08 }, 0.82)
        .fromTo('[data-done]', { autoAlpha: 0, y: 12, scale: 0.96 }, { autoAlpha: 1, y: 0, scale: 1, duration: 0.08, ease: 'back.out(1.6)' }, 0.88)
        .to({}, { duration: 0.06 });
      // Once sent, the film flies the whole way by itself. Asked for a little early, so it lands before the scene scrolls away.
      const reel = gsap.timeline({ paused: true }).add(tl.timeScale(PACE));
      return playhead(reel, RESTS.map((t) => t / PACE), () => Math.min(1, hold.progress * 1.2));
    });
    mm.add(MQ.still, () => {
      gsap.set('[data-say], [data-done], [data-glow]', { autoAlpha: 1 });
      gsap.set('[data-meter]', { scaleX: 1 });
      gsap.set('[data-arc]', { drawSVG: '100%' });
      pct.textContent = `${SIZE} of ${SIZE} GB · 100%`;
    });
  }, { scope: root });

  return (
    <section ref={root} className="relative">
      {/* Three arrangements of the same scene. Wide windows: text over the sky, painting along the bottom, card on the sea.
          Upright tablets: painting along the bottom, text and card centred in what is left above it. Phones: one after the other. */}
      <div data-pin className="relative flex min-h-[100svh] flex-col justify-center overflow-hidden md:h-[100svh] md:portrait:pb-[42.4vw]">
        <div className="col relative z-10 pt-[clamp(72px,11svh,96px)] md:landscape:absolute md:landscape:inset-x-0 md:landscape:top-0 md:landscape:pt-[14svh]">
          <p className="eyebrow"><span className="text-dim">02</span>&ensp;no copy? coming soon</p>
          <h2 className="mt-4 max-w-[13ch] text-[clamp(34px,4.2vw,58px)] font-semibold leading-[1.02] tracking-[-0.035em]">Soon, a friend sends it straight to you.</h2>
          <p className="mt-5 max-w-[42ch] text-[clamp(16px,1.35vw,19px)] leading-[1.55] text-mist">The film will go from their computer to yours, in its original quality. We’re still working on it: for now, everyone opens their own copy.</p>
        </div>

        <div className="relative mt-[46px] aspect-[1527/647] w-full md:absolute md:inset-x-0 md:bottom-0 md:mt-0">
          <img src="/art/coasts.webp" alt="Two cabins on far shores of a sea at night, a full moon between them" className="absolute inset-0 h-full w-full object-cover" loading="lazy" />
          <div className="pointer-events-none absolute inset-x-0 top-0 h-[45%] bg-gradient-to-b from-night to-transparent" />
          <svg viewBox="0 0 1527 647" preserveAspectRatio="xMidYMid slice" className="absolute inset-0 h-full w-full" aria-hidden="true">
            <defs>
              <filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="14" /></filter>
              <linearGradient id="beam" x1="0" x2="1"><stop offset="0" stopColor="#FFB547" /><stop offset="1" stopColor="#FFE2A0" /></linearGradient>
            </defs>
            <path data-arc-path d={ARC} fill="none" stroke="none" />
            <path d={ARC} fill="none" stroke="rgba(255,255,255,.12)" strokeWidth="2" strokeDasharray="2 10" strokeLinecap="round" />
            <path data-arc d={ARC} fill="none" stroke="url(#beam)" strokeWidth="3.5" strokeLinecap="round" style={{ filter: 'drop-shadow(0 0 8px rgba(255,181,71,.8))' }} />
            <circle data-glow cx="1416" cy="494" r="46" fill="#FFC56A" filter="url(#soft)" opacity="0" />
            <g data-packet opacity="0">
              <circle r="34" fill="#FFB547" opacity=".3" filter="url(#soft)" />
              <circle r="27" fill="rgba(14,13,18,.72)" stroke="rgba(255,255,255,.18)" strokeWidth="3" />
              <circle data-ring r="27" fill="none" stroke="#FFB547" strokeWidth="3.5" strokeLinecap="round" transform="rotate(-90)" />
              <path d="M-13 -1.5 14 -11 5 13 0.5 3.5Z" fill="#F2EBDD" /><path d="M0.5 3.5 14 -11" stroke="#16131C" strokeWidth="1.6" fill="none" />
            </g>
          </svg>

          {/* Never over the moon or the film's path: above and below the painting on phones, either side of the moon on upright tablets. */}
          <div className="pointer-events-none absolute right-[3%] max-md:bottom-[calc(100%-18px)] md:portrait:bottom-[88%] md:landscape:top-[36%]">
            <p data-say="rania" className="bubble invisible opacity-0"><Face kind="cloud" mood="sad" size={36} /><b style={{ color: CAST.rania.ink }}>Rania</b> wait, I don’t have it</p>
          </div>
          <div className="pointer-events-none absolute left-[3%] max-md:top-[calc(100%-14px)] md:portrait:bottom-[88%] md:landscape:top-[46%]">
            <p data-say="hussam" className="bubble invisible opacity-0"><Face kind="llama" size={36} /><b style={{ color: CAST.hussam.ink }}>Hussam</b> sending it. same quality as mine</p>
          </div>
        </div>

        {/* On wide windows the card starts where Hussam's rocks end, at 18% of the painting. */}
        <div className="col relative z-10 mb-4 mt-[42px] md:mb-0 md:portrait:mt-12 md:landscape:absolute md:landscape:inset-x-0 md:landscape:bottom-[5svh] md:landscape:mt-0"><div className="max-w-[440px] md:landscape:ml-[max(0px,calc(18vw-max(0px,(100vw-1200px)/2)-clamp(20px,4vw,48px)))]">
          <div className="rounded-2xl border border-white/10 bg-ink/80 p-4 shadow-2xl backdrop-blur-xl">
            <div className="flex items-center justify-between text-[14px]">
              <span className="font-semibold">The Long Ridge.mkv</span>
              <span data-pct className="tc">0.0 of {SIZE} GB · 0%</span>
            </div>
            <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/10"><div data-meter className="h-full origin-left scale-x-0 rounded-full bg-amber" /></div>
            <p data-done className="invisible mt-3 flex items-center gap-2 text-[14px] text-mint opacity-0">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m5 12.5 4.5 4.5L19 7" /></svg>
              Rania has it now. Same file, checked.
            </p>
          </div>
        </div></div>
      </div>
    </section>
  );
}
