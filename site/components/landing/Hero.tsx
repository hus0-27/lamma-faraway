'use client';
import { useRef } from 'react';
import { Face } from '../Face';
import { gsap, MQ, SplitText, useGSAP } from './gsap';

// The painting is 1412 × 789; everything inside it is placed in those units.
const W = 1412, H = 789;
const SCREEN = { x: 610, y: 142, w: 162, h: 132 };
const WINDOWS = [
  { kind: 'owl', mood: 'happy', x: 236, y: 548, s: 52 },
  { kind: 'cat', mood: 'lol', x: 448, y: 500, s: 40 },
  { kind: 'cloud', mood: 'adore', x: 688, y: 476, s: 40 },
  { kind: 'penguin', mood: 'hype', x: 934, y: 530, s: 38 },
  { kind: 'ghost', mood: 'shook', x: 1164, y: 596, s: 40 },
] as const;

export function Hero({ href, label, meta }: { href: string; label: string; meta: string }) {
  const root = useRef<HTMLElement>(null);

  useGSAP(() => {
    const stage = root.current!.querySelector<HTMLElement>('[data-stage]')!;
    const world = root.current!.querySelector<HTMLElement>('[data-world]')!;

    // Cover the window with the painting, keeping the TV in view on any shape of screen.
    const place = () => {
      const vw = stage.clientWidth, vh = stage.clientHeight;
      const s = Math.max(vw / W, vh / H);
      const x = (vw - W * s) / 2;
      const y = Math.min(0, (vh - H * s) * 0.55);
      gsap.set(world, { x, y, scale: s, transformOrigin: '0 0' });
      return { vw, vh, s, x, y };
    };
    let fit = place();

    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      // The screen switches on like an old set: a bright line that opens into the picture.
      const on = gsap.timeline({ delay: 0.25 });
      on.fromTo('[data-screen]', { scaleY: 0.015, scaleX: 0.6, filter: 'brightness(3)' }, { scaleY: 1, scaleX: 1, filter: 'brightness(1)', duration: 0.7, ease: 'expo.out' })
        .from('[data-window]', { scale: 0.6, autoAlpha: 0, y: 10, duration: 0.6, ease: 'back.out(1.7)', stagger: { each: 0.09, from: 'center' } }, '-=0.35');

      const split = SplitText.create('[data-title]', { type: 'chars, words', mask: 'chars' });
      on.from(split.chars, { yPercent: 110, duration: 0.9, ease: 'expo.out', stagger: 0.025 }, 0.35)
        .from('[data-lede] > *', { y: 16, autoAlpha: 0, duration: 0.8, stagger: 0.07 }, 0.7);

      // Scrolling walks you into the television until its picture is the whole window.
      const zoom = gsap.timeline({
        scrollTrigger: { trigger: root.current, start: 'top top', end: '+=140%', scrub: 0.8, pin: stage, anticipatePin: 1, invalidateOnRefresh: true },
      });
      const cx = SCREEN.x + SCREEN.w / 2, cy = SCREEN.y + SCREEN.h / 2;
      zoom.to('[data-lede]', { autoAlpha: 0, y: -40, duration: 0.25, ease: 'none' }, 0)
        .to('[data-hint]', { autoAlpha: 0, duration: 0.1, ease: 'none' }, 0)
        .to(world, {
          duration: 1, ease: 'power2.in',
          // Grow around the screen's centre until the screen covers the window.
          x: () => fit.vw / 2 - cx * zoomScale(),
          y: () => fit.vh / 2 - cy * zoomScale(),
          scale: () => zoomScale(),
        }, 0)
        .to('[data-houses]', { autoAlpha: 0, filter: 'blur(6px)', duration: 0.5, ease: 'none' }, 0.25)
        .to('[data-film]', { filter: 'brightness(1)', duration: 0.6, ease: 'none' }, 0.4)
        .to('[data-scan]', { autoAlpha: 0, duration: 0.3, ease: 'none' }, 0.55)
        .fromTo('[data-room]', { autoAlpha: 0, y: 24 }, { autoAlpha: 1, y: 0, duration: 0.18, ease: 'power2.out' }, 0.86);

      function zoomScale() {
        return Math.max(fit.vw / SCREEN.w, fit.vh / SCREEN.h) * 1.08;
      }
    });

    const onResize = () => { fit = place(); };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, { scope: root });

  return (
    <section ref={root} id="top" className="relative">
      <div data-stage className="relative h-[100svh] w-full overflow-hidden bg-night">
        <div data-world className="absolute left-0 top-0 will-change-transform" style={{ width: W, height: H }}>
          <div data-houses className="absolute inset-0">
            <img src="/b/806b3b3e550f3ef8f48883343b63d0a6.webp" alt="" className="absolute inset-0 h-full w-full select-none" draggable={false} />
            {WINDOWS.map((w, i) => (
              <div key={i} data-window className="absolute" style={{ left: w.x, top: w.y }}>
                <Face kind={w.kind} mood={w.mood} size={w.s} className="bob" style={{ animationDelay: `${i * 0.7}s` }} />
              </div>
            ))}
          </div>
          {/* The TV's picture, laid over the painting's blank screen. */}
          <div data-screen className="absolute overflow-hidden rounded-[18px] bg-black" style={{ left: SCREEN.x, top: SCREEN.y, width: SCREEN.w, height: SCREEN.h }}>
            <img data-film src="/b/929ea1cba3abdd17ce61091ece450807.webp" alt="" className="kb absolute inset-0 h-full w-full object-cover" style={{ filter: 'brightness(.92)' }} />
            <div data-scan className="absolute inset-0 bg-[repeating-linear-gradient(0deg,rgba(0,0,0,.18)_0_1px,transparent_1px_3px)] mix-blend-multiply" />
            <div className="absolute inset-0 shadow-[inset_0_0_24px_rgba(0,0,0,.55)]" />
          </div>
        </div>

        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[62%] bg-gradient-to-t from-night via-night/85 to-transparent md:h-[24%] md:via-night/60" />
        {/* Once you're inside the picture, you're in the room. */}
        <div data-room className="pointer-events-none invisible absolute inset-x-0 bottom-[7svh] flex justify-center px-4 opacity-0">
          <div className="flex items-center gap-4 rounded-full border border-white/10 bg-ink/75 py-2 pl-2 pr-5 shadow-2xl backdrop-blur-xl">
            <div className="flex -space-x-2">
              {(['llama', 'cat', 'cloud', 'penguin', 'owl', 'ghost'] as const).map((k) => (
                <Face key={k} kind={k} mood="happy" size={34} className="rounded-full ring-2 ring-ink" />
              ))}
            </div>
            <div className="leading-tight">
              <div className="text-[15px] font-semibold">6 in the room</div>
              <div className="tc">The Long Ridge · 0:00:12 / 1:52:00</div>
            </div>
          </div>
        </div>

        <div data-lede className="absolute inset-x-0 bottom-[9svh] mx-auto max-w-[1240px] px-6 md:bottom-auto md:top-[19svh] md:px-10">
          <p className="eyebrow mb-5">Lamma Faraway</p>
          <h1 data-title className="max-w-[9ch] text-[clamp(52px,8.4vw,128px)] font-semibold leading-[.9] tracking-[-0.045em] text-cream">so what we watching</h1>
          <p className="mt-6 max-w-[34ch] text-[clamp(17px,1.5vw,20px)] leading-[1.45] text-mist">
            Watch your own films with friends far away. Same second, same scene, everyone on their own screen.
          </p>
          <div className="mt-8 flex flex-wrap items-center gap-3">
            <a href={href} className="press btn-amber inline-flex h-[54px] items-center gap-2.5 rounded-full px-7 text-[16px] font-semibold">
              <DownloadGlyph /> {label}
            </a>
            <a href="#how" className="press btn-ghost inline-flex h-[54px] items-center rounded-full px-6 text-[16px] font-medium">See an evening</a>
          </div>
          <p className="tc mt-4">{meta}</p>
        </div>

        <div data-hint className="absolute bottom-6 left-1/2 hidden -translate-x-1/2 md:block">
          <span className="tc flex items-center gap-2 text-mist"><span className="h-6 w-[1.5px] animate-pulse rounded bg-amber" /> scroll into the TV</span>
        </div>
      </div>
    </section>
  );
}

export function DownloadGlyph() {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 4v11" /><path d="m7 10 5 5 5-5" /><path d="M5 20h14" />
    </svg>
  );
}
