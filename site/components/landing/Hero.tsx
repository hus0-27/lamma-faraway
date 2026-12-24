'use client';
import { useEffect, useRef, useState } from 'react';
import homes from '@/lib/homes.json';
import type { Kind } from '@/lib/faces';
import { Face } from '../Face';
import { gsap, MQ, SplitText, useGSAP } from './gsap';
import { curtain } from './ready';
import type { Download } from './useDownload';

// The painting's own units: a 1412 × 789 stage, as on the design canvas.
const W = 1412, H = 789;
const SCREEN = { x: 616, y: 148, w: 149, h: 120 };
// The little planet: a disc far bigger than the stage, with nine homes standing on it.
const R = 1500, CX = 706, TOP = 600, HOME_SCALE = 1.22;
const ORDER: [keyof typeof homes, number][] = [['oslo', -46], ['constantine', -34.5], ['montreal', -23], ['saopaulo', -11.5], ['kl', 0], ['lyon', 11.5], ['seoul', 23], ['kyoto', 34.5], ['istanbul', 46]];
const LIFT: Record<string, number> = { lyon: 12, seoul: 14 };
// What the TV flips through, like someone channel-surfing.
const CHANNELS = ['lighthouse', 'robot', 'moon', 'caravan', 'ghosts', 'bike', 'poster'];
const CHANNEL_SECONDS = 2.6;

type Home = { w: number; h: number; ox: number; oy: number; tilt: number; win: number[] | null; face?: string };

function HomeOnPlanet({ name, theta, i }: { name: string; theta: number; i: number }) {
  const m = (homes as Record<string, Home>)[name];
  const size = m.win ? Math.floor(Math.min(m.win[2], m.win[3]) * 0.98) : 0;
  return (
    <div data-home className="absolute" style={{ left: R - m.ox, top: -m.oy + 4, width: m.w, height: m.h, transformOrigin: `${m.ox}px ${m.oy - 4 + R}px`, transform: `rotate(${theta}deg)` }}>
      <div className="absolute inset-0" style={{ transformOrigin: `${m.ox}px ${m.oy}px`, transform: `rotate(${-m.tilt}deg) scale(${HOME_SCALE})` }}>
        {m.win && (
          // The friend sits behind the glass: under the painting, turned with the house.
          <div className="absolute" style={{ left: m.win[0] - 6, top: m.win[1] - 6, width: m.win[2] + 12, height: m.win[3] + 12, transform: `rotate(${m.tilt}deg)` }}>
            <div className="window-glow absolute inset-0 overflow-hidden" style={{ animationDelay: `${-i * 1.7}s` }}>
              <span className="window-face absolute left-1/2 flex" style={{ bottom: LIFT[name] ?? -3, marginLeft: -size / 2, animationDelay: `${-i * 1.1}s` }}>
                <Face kind={m.face as Kind} mood="happy" size={size} />
              </span>
            </div>
          </div>
        )}
        <img src={`/art/homes/${name}.webp`} alt="" data-first={Math.abs(theta) <= 23 ? '' : undefined} className="absolute left-0 top-0 block select-none" style={{ width: m.w, height: m.h }} draggable={false} />
      </div>
    </div>
  );
}

export function Hero({ dl }: { dl: Download }) {
  const root = useRef<HTMLElement>(null);
  const [channel, setChannel] = useState(0);
  const [snow, setSnow] = useState(false);

  // Channel-surfing: a burst of static, then the next film.
  useEffect(() => {
    if (window.matchMedia(MQ.still).matches) return;
    let off: ReturnType<typeof setTimeout>;
    const id = setInterval(() => {
      if (document.hidden) return;
      setSnow(true);
      setChannel((c) => (c + 1) % CHANNELS.length);
      off = setTimeout(() => setSnow(false), 240);
    }, CHANNEL_SECONDS * 1000);
    return () => { clearInterval(id); clearTimeout(off); };
  }, []);

  useGSAP(() => {
    const stage = root.current!.querySelector<HTMLElement>('[data-stage]')!;
    const world = root.current!.querySelector<HTMLElement>('[data-world]')!;

    // Cover the window with the painting, keeping the TV in view on any shape of screen.
    // .hero-world in globals.css says the same in CSS, so the painting is in place before any script: change both together.
    const place = () => {
      const vw = stage.clientWidth, vh = stage.clientHeight;
      const s = Math.max(vw / W, vh / H);
      const x = (vw - W * s) / 2;
      const y = Math.min(0, (vh - H * s) * 0.55);
      gsap.set(world, { x, y, scale: s, transformOrigin: '0 0' });
      return { vw, vh, s, x, y };
    };
    let fit = place();
    let reframe = () => {};

    const mm = gsap.matchMedia();
    mm.add(MQ.motion, (ctx) => {
      // From here on the opening is held on screen, so the story may tuck itself underneath (see .story-sheet).
      document.documentElement.dataset.held = '';
      let left = false;
      // The set switches on like an old TV: a bright line that opens into the picture.
      const enter = () => {
      const on = gsap.timeline({ delay: 0.1 });
      on.fromTo('[data-screen]', { scaleY: 0.015, scaleX: 0.6, filter: 'brightness(3)' }, { scaleY: 1, scaleX: 1, filter: 'brightness(1)', duration: 0.7, ease: 'expo.out' })
        .from('[data-home]', { autoAlpha: 0, duration: 0.9, ease: 'power2.out', stagger: { each: 0.07, from: 'center' } }, '-=0.4')
        .from('[data-planet]', { rotation: 9, duration: 1.8, ease: 'expo.out' }, '<');

      const split = SplitText.create('[data-title]', { type: 'chars, words', mask: 'chars' });
      on.from(split.chars, { yPercent: 110, duration: 0.9, ease: 'expo.out', stagger: 0.025 }, 0.35)
        .from('[data-lede] > *:not([data-title])', { y: 16, autoAlpha: 0, duration: 0.8, stagger: 0.07 }, 0.7)
        // Whole letters again: the masks they rose from trim the tail of the g.
        .add(() => split.revert(), 1.9);
      };
      curtain.then(() => { if (!left && window.scrollY < 50) ctx.add(enter); });

      // Scrolling turns the little world, then walks you into the television.
      const cx = SCREEN.x + SCREEN.w / 2, cy = SCREEN.y + SCREEN.h / 2;
      const zoomScale = () => Math.max(fit.vw / SCREEN.w, fit.vh / SCREEN.h) * 1.16;
      // The camera: z is how far into the TV we are (0 outside, 1 inside the picture), d is the
      // drift once the story starts rising. Zoom is exponential, so it feels like one steady
      // push that eases to a stop inside the picture instead of slamming into it.
      const cam = { z: 0, d: 0 };
      const frame = () => {
        const s = fit.s * Math.pow(zoomScale() / fit.s, cam.z);
        const px = gsap.utils.interpolate(fit.x + cx * fit.s, fit.vw / 2, cam.z);
        const py = gsap.utils.interpolate(fit.y + cy * fit.s, fit.vh / 2, cam.z) - cam.d * fit.vh * 0.07;
        gsap.set(world, { x: px - cx * s, y: py - cy * s, scale: s });
      };
      reframe = frame;
      const zoom = gsap.timeline({
        scrollTrigger: { trigger: root.current, start: 'top top', end: '+=250%', scrub: 0.8, pin: stage, anticipatePin: 1, invalidateOnRefresh: true },
      });
      zoom.to('[data-lede]', { autoAlpha: 0, y: -40, duration: 0.22, ease: 'none' }, 0)
        .to('[data-hint]', { autoAlpha: 0, duration: 0.08, ease: 'none' }, 0)
        .to('[data-planet]', { rotation: -23, duration: 0.6, ease: 'none' }, 0)
        // The surfing stops on tonight's film.
        .to('[data-tonight]', { autoAlpha: 1, duration: 0.1, ease: 'none' }, 0.3)
        .to(cam, { z: 1, duration: 0.65, ease: 'power2.inOut', onUpdate: frame }, 0.35)
        // The set stays solid all the way: you pass through its glass, and the glass clears.
        .set('[data-planet]', { autoAlpha: 0 }, 0.78)
        .to('[data-scan]', { autoAlpha: 0, duration: 0.3, ease: 'none' }, 0.55)
        .to('[data-vig]', { autoAlpha: 0, duration: 0.3, ease: 'none' }, 0.68)
        .fromTo('[data-room]', { autoAlpha: 0, y: 24 }, { autoAlpha: 1, y: 0, duration: 0.08, ease: 'power2.out' }, 0.92)
        // The last window-height of scroll: the story rises over the film like a sheet, while the
        // picture dims and drifts up behind it. (2/3 of a beat is exactly that last 100% of 250%.)
        .to('[data-dim]', { autoAlpha: 1, duration: 2 / 3, ease: 'none' }, 1)
        .to(cam, { d: 1, duration: 2 / 3, ease: 'none', onUpdate: frame }, 1)
        .to('[data-room]', { y: () => -fit.vh * 0.12, duration: 2 / 3, ease: 'none' }, 1);
      return () => { left = true; delete document.documentElement.dataset.held; };
    });

    const onResize = () => { fit = place(); reframe(); };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, { scope: root });

  return (
    <section ref={root} id="top" className="relative" aria-label="A small planet with friends’ homes, each with a lit window, all watching the same floating TV">
      <div data-stage className="relative h-[100svh] w-full overflow-hidden bg-[#0C0A11]">
        <div data-world className="hero-world absolute left-0 top-0 will-change-transform" style={{ width: W, height: H }}>
          {/* The TV's picture sits behind the painting and shows through its cut-out screen. */}
          <div data-screen className="absolute overflow-hidden bg-[#0B0A12]" style={{ left: SCREEN.x - 5, top: SCREEN.y - 5, width: SCREEN.w + 10, height: SCREEN.h + 10 }}>
            {CHANNELS.map((c, i) => (
              <img key={c} src={`/art/p-${c}.webp`} alt="" data-first={i === 0 ? '' : undefined} fetchPriority={i === 0 ? 'high' : 'low'} className="absolute inset-0 h-full w-full object-cover" style={{ opacity: i === channel ? 1 : 0 }} />
            ))}
            <span className="tv-static absolute -inset-5" style={{ opacity: snow ? 0.95 : 0 }} />
            <img data-tonight src="/art/still.webp" alt="" fetchPriority="low" className="kb invisible absolute inset-0 h-full w-full object-cover opacity-0" />
            <span data-vig className="absolute inset-0" style={{ boxShadow: 'inset 0 0 26px 8px rgba(8,6,12,.75)' }} />
            <span data-scan className="absolute inset-0" style={{ background: 'radial-gradient(ellipse at 40% 20%, rgba(255,255,255,.16), transparent 60%), linear-gradient(transparent 50%, rgba(0,0,0,.08) 50%) 0 0 / 100% 4px' }} />
          </div>
          <div data-ground className="absolute inset-0">
            <img src="/b/ba5becd5490fc5a8e689162930c8b762.webp" alt="" data-first="" fetchPriority="high" className="absolute inset-0 block select-none" style={{ width: W, height: H }} draggable={false} />
            <div data-planet className="absolute" style={{ left: CX - R, top: TOP, width: 2 * R, height: 2 * R }}>
              <div className="absolute inset-0 rounded-full" style={{ background: 'radial-gradient(circle at 50% 0%, #8A5D60 0%, #70505A 2.5%, #5E4352 6%, #48344A 11%, #2A1F33 22%)', boxShadow: '0 -1px 0 rgba(255,210,165,.6), 0 -24px 70px rgba(255,170,90,.22)' }} />
              {ORDER.map(([name, theta], i) => <HomeOnPlanet key={name} name={name} theta={theta} i={i} />)}
            </div>
            <span className="pointer-events-none absolute left-1/2 -ml-[550px] h-[300px] w-[1100px] rounded-full mix-blend-screen" style={{ top: TOP - 60, background: 'radial-gradient(ellipse, rgba(255,190,110,.20), transparent 70%)' }} />
            <i className="shooting-star absolute left-[1060px] top-[70px] h-[2px] w-[130px] rounded" />
          </div>
        </div>

        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[58%] bg-gradient-to-t from-night via-night/80 to-transparent md:h-[120px] md:via-transparent" />

        {/* Once you're inside the picture, you're in the room. */}
        <div data-room className="pointer-events-none invisible absolute inset-x-0 bottom-[7svh] flex justify-center px-4 opacity-0">
          <div className="flex items-center gap-4 rounded-full border border-white/10 bg-ink/75 py-2 pl-2 pr-5 shadow-2xl backdrop-blur-xl">
            <div className="flex -space-x-2">
              {(['llama', 'cat', 'cloud', 'penguin', 'owl', 'ghost'] as const).map((k) => (
                <Face key={k} kind={k} mood="happy" size={36} className="rounded-full ring-2 ring-ink" />
              ))}
            </div>
            <div className="leading-tight">
              <div className="text-[15px] font-semibold">6 in the room</div>
              <div className="tc">The Long Ridge · 0:00:12 / 1:52:00</div>
            </div>
          </div>
        </div>

        <div data-dim className="pointer-events-none invisible absolute inset-0 bg-[#0C0A11]/75 opacity-0" />
        <div data-lede className="absolute inset-x-0 bottom-0 mx-auto max-w-[1200px] px-[clamp(20px,4vw,48px)] max-lg:bg-gradient-to-t max-lg:from-[#0C0B10] max-lg:via-[#0C0B10]/80 max-lg:to-transparent max-lg:pb-[7svh] max-lg:pt-28 lg:bottom-auto lg:top-[12svh]">
          {/* On wide screens the words live in the strip of sky left of the TV, and size themselves to it. */}
          <div className="hero-words">
          <h1 data-title className="font-semibold leading-[.92] tracking-[-0.045em] text-cream">so what<br />we watching</h1>
          <p className="mt-5 max-w-[34ch] text-[clamp(16px,1.4vw,19px)] leading-[1.45] text-mist lg:[@media(max-height:680px)]:hidden">
            Your own films, with friends far away. Same second, everyone on their own screen.
          </p>
          <div className="mt-7 flex flex-wrap items-center gap-3 lg:w-max lg:flex-nowrap lg:gap-2.5 [@media(max-height:700px)]:mt-5">
            <a href={dl.href} onClick={dl.start} className="press btn-amber inline-flex h-[54px] items-center gap-2.5 rounded-full px-7 text-[16px] font-semibold">
              <DownloadGlyph /> {dl.label}
            </a>
            <a href="#evening" className="hero-ghost press btn-ghost inline-flex h-[54px] items-center rounded-full px-6 text-[16px] font-medium">See an evening</a>
          </div>
          <DownloadNote dl={dl} className="mt-4" />
          </div>
        </div>

        <a data-hint href="#how" aria-label="Scroll to the story" className="press absolute bottom-6 left-1/2 hidden h-11 w-11 -translate-x-1/2 items-center justify-center rounded-full border border-white/15 bg-ink/50 text-cream backdrop-blur md:flex">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
        </a>
      </div>
    </section>
  );
}

/** The small line under the button: what you get, then the one step the first opening may need. */
export function DownloadNote({ dl, className = '' }: { dl: Download; className?: string }) {
  return (
    <p aria-live="polite" className={`tc text-balance ${className}`}>
      {dl.help ? <span key="help" className="inline-block animate-[rise_300ms_cubic-bezier(.23,1,.32,1)] text-mist">{dl.help}</span> : dl.meta}
    </p>
  );
}

export function DownloadGlyph({ size = 20 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 4v11" /><path d="m7 10 5 5 5-5" /><path d="M5 20h14" />
    </svg>
  );
}
