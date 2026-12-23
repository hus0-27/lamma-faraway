'use client';
import { useRef } from 'react';
import { CAST, type Who } from '@/lib/faces';
import type { Mood } from '@/lib/faces';
import { FILM, hms } from '@/lib/site';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { playhead } from './playhead';

// The evening, beat by beat. `at` is a point on a 0–10 scroll line.
const CHAT: { who: Who; text: string; at: number; mood?: Mood }[] = [
  { who: 'hussam', text: 'everyone ready?', at: 0.1 },
  { who: 'amine', text: 'skip it, skip it', at: 1.25, mood: 'hype' },
  { who: 'yacine', text: 'NO WAY', at: 2.4, mood: 'laugh' },
  { who: 'rania', text: 'wifi died, one sec', at: 3.4, mood: 'sad' },
  { who: 'rania', text: 'back. it caught me up', at: 4.4 },
  { who: 'amine', text: 'pause! snacks', at: 5.2 },
  { who: 'sami', text: 'sorry, here now', at: 6.6, mood: 'shy' },
  { who: 'lina', text: 'I’m not crying', at: 7.6, mood: 'sob' },
  { who: 'hussam', text: 'same time next week?', at: 9.45, mood: 'love' },
];
const MEMBERS: Who[] = ['hussam', 'yacine', 'rania', 'amine', 'lina', 'sami'];
const REACTS: Partial<Record<Who, ['laugh' | 'sob', Mood]>> = { yacine: ['laugh', 'laugh'], hussam: ['laugh', 'lol'], amine: ['laugh', 'laugh'], lina: ['sob', 'sob'], rania: ['sob', 'sob'] };
// Where the film is at each point of the scroll line: the intro gets skipped, the snack break holds still.
const CLOCK: [number, number][] = [[0, 0], [0.95, 0], [1.6, 38], [1.62, 130], [5.2, 3012], [6.0, 3012], [9.4, FILM.length], [10, FILM.length]];
const filmAt = (t: number) => {
  for (let i = 1; i < CLOCK.length; i++) {
    const [t0, f0] = CLOCK[i - 1], [t1, f1] = CLOCK[i];
    if (t <= t1) return f0 + ((t - t0) / (t1 - t0 || 1)) * (f1 - f0);
  }
  return FILM.length;
};
// Where the evening may rest when the scroll does: between things happening, never in the middle of one.
// Everyone's here · intro skipped · the laugh · wifi gone · caught up · paused · Sami's in · the cry · credits · next week?
const RESTS = [1.5, 2.3, 3.39, 4.3, 5.18, 5.92, 7.4, 8.5, 9.35, 10];
const CREDITS = 8.55;
const ROW = 50;

export function Evening() {
  const root = useRef<HTMLElement>(null);

  useGSAP(() => {
    const tcEl = root.current!.querySelector<HTMLElement>('[data-tc]')!;
    const seek = root.current!.querySelector<HTMLElement>('[data-seek]')!;
    const show = (t: number) => {
      const f = filmAt(t);
      tcEl.textContent = `${hms(f)} / ${hms(FILM.length)}`;
      seek.style.transform = `scaleX(${(f / FILM.length).toFixed(4)})`;
    };

    const mm = gsap.matchMedia();
    mm.add({ wide: MQ.wide, motion: MQ.motion }, (ctx) => {
      const { wide, motion } = ctx.conditions as { wide: boolean; motion: boolean };
      if (!motion) return;
      const LINES = wide ? 4 : 3; // how many chat lines stay up at once
      const msgs = gsap.utils.toArray<HTMLElement>('[data-msg]');
      const hold = ScrollTrigger.create({ trigger: root.current, start: 'top top', end: '+=330%', pin: '[data-pin]', anticipatePin: 1 });
      const tl = gsap.timeline({
        paused: true,
        defaults: { ease: 'none' },
        onUpdate() { show(this.time()); },
      });
      const pop = { autoAlpha: 1, y: 0, scale: 1, duration: 0.18, ease: 'back.out(1.7)' };

      // Countdown over a dimmed picture.
      tl.set('[data-dim]', { autoAlpha: 0.6 }, 0);
      ['3', '2', '1'].forEach((n, i) => {
        tl.fromTo(`[data-count="${n}"]`, { autoAlpha: 0, scale: 1.4 }, { autoAlpha: 1, scale: 1, duration: 0.1, ease: 'expo.out' }, 0.2 + i * 0.25)
          .to(`[data-count="${n}"]`, { autoAlpha: 0, duration: 0.08 }, 0.38 + i * 0.25);
      });
      tl.to('[data-dim]', { autoAlpha: 0, duration: 0.2 }, 0.9);

      // Skip intro, pressed by the room.
      tl.fromTo('[data-skip]', { autoAlpha: 0, y: 8 }, { autoAlpha: 1, y: 0, duration: 0.12, ease: 'expo.out' }, 1.0)
        .to('[data-skip]', { scale: 0.94, backgroundColor: '#FFB547', color: '#16131C', duration: 0.06 }, 1.55)
        .to('[data-skip]', { scale: 1, autoAlpha: 0, duration: 0.1 }, 1.66)
        .fromTo('[data-flash]', { autoAlpha: 0.35 }, { autoAlpha: 0, duration: 0.15, immediateRender: false }, 1.6);

      // Laughs float up.
      const float = (sel: string, at: number) => tl.fromTo(sel, { y: 0, autoAlpha: 0, scale: 0.7 }, { keyframes: { autoAlpha: [0, 1, 1, 0] }, y: -150, scale: 1, duration: 0.68, stagger: 0.12, ease: 'power1.out' }, at);
      float('[data-react="laugh"]', 2.45);

      // Rania's wifi drops, then she's caught up without anyone waiting.
      tl.to('[data-member="rania"]', { filter: 'grayscale(1) brightness(.6)', duration: 0.1 }, 3.4)
        .fromTo('[data-chip="lost"]', { autoAlpha: 0, y: -8 }, { autoAlpha: 1, y: 0, duration: 0.12, ease: 'expo.out' }, 3.45)
        .to('[data-chip="lost"]', { autoAlpha: 0, duration: 0.08 }, 4.35)
        .to('[data-member="rania"]', { filter: 'grayscale(0) brightness(1)', duration: 0.1 }, 4.4)
        .fromTo('[data-chip="back"]', { autoAlpha: 0, y: -8 }, { autoAlpha: 1, y: 0, duration: 0.12, ease: 'expo.out' }, 4.45)
        .to('[data-chip="back"]', { autoAlpha: 0, duration: 0.08 }, 5.1);

      // Snack break: everyone's picture stops at once.
      tl.to('[data-dim]', { autoAlpha: 0.5, duration: 0.1 }, 5.25)
        .fromTo('[data-pause]', { autoAlpha: 0, scale: 0.9 }, { autoAlpha: 1, scale: 1, duration: 0.12, ease: 'back.out(1.6)' }, 5.25)
        .to('[data-pause]', { autoAlpha: 0, duration: 0.1 }, 5.95)
        .to('[data-dim]', { autoAlpha: 0, duration: 0.1 }, 5.95);

      // Sami turns up late and lands on the same second as everyone.
      tl.fromTo('[data-member="sami"]', { autoAlpha: 0, scale: 0.6, width: 0, marginLeft: -8 }, { autoAlpha: 1, scale: 1, width: 36, marginLeft: 0, duration: 0.14, ease: 'back.out(1.8)' }, 6.55)
        .fromTo('[data-chip="late"]', { autoAlpha: 0, y: -8 }, { autoAlpha: 1, y: 0, duration: 0.12, ease: 'expo.out' }, 6.6)
        .to('[data-chip="late"]', { autoAlpha: 0, duration: 0.08 }, 7.3);

      float('[data-react="sob"]', 7.65);

      // Credits.
      tl.to('[data-dim]', { autoAlpha: 0.78, duration: 0.3 }, CREDITS)
        .fromTo('[data-credits]', { autoAlpha: 0, y: 50 }, { autoAlpha: 1, y: 0, duration: 0.45, ease: 'power2.out' }, 8.6);

      // The chat stacks up from the bottom; old lines drift away.
      CHAT.forEach((m, i) => {
        tl.fromTo(msgs[i], { autoAlpha: 0, y: 12, scale: 0.96 }, pop, m.at);
        // The talk has cleared by the credits, so the last line lands on its own.
        if (m.at > CREDITS) { tl.to(msgs.slice(0, i), { autoAlpha: 0, duration: 0.2 }, CREDITS); return; }
        for (let j = 0; j < i; j++) tl.to(msgs[j], { y: -(i - j) * ROW, autoAlpha: i - j >= LINES ? 0 : 1 - (i - j) * 0.12, duration: 0.12, ease: 'power2.out' }, m.at);
      });
      tl.to({}, { duration: 0.3 }, 9.7);
      // The scroll sets how far and how briskly; the evening plays itself.
      return playhead(tl, RESTS, () => hold.progress);
    });
    mm.add(MQ.still, () => {
      show(9.4);
      gsap.set('[data-msg]:last-child', { autoAlpha: 1 });
      gsap.set('[data-credits]', { autoAlpha: 1 });
      gsap.set('[data-dim]', { autoAlpha: 0.78 });
    });
  }, { scope: root });

  return (
    <section ref={root} id="evening" className="relative bg-night">
      <div data-pin className="flex min-h-[100svh] flex-col items-center justify-center gap-6 bg-night px-[clamp(16px,4vw,48px)] py-6 md:h-[100svh] md:py-0 min-[900px]:max-[1380px]:pl-[124px]">
        <div className="w-full" style={{ maxWidth: 'max(min(100%, 420px), min(1120px, calc((100svh - 250px) * 16 / 9)))' }}>
        <header>
          <p className="eyebrow"><span className="text-dim">04</span>&ensp;the evening</p>
          <h2 className="mt-3 text-[clamp(30px,3.6vw,52px)] font-semibold leading-[1.04] tracking-[-0.035em]">A whole evening, together.</h2>
          <p className="mt-3 max-w-[54ch] text-[clamp(15px,1.2vw,18px)] leading-[1.5] text-mist">Skip the intro as a room. Lose wifi and catch up. Pause for snacks. Turn up late and land on the same second.</p>
        </header>

        <div className="relative mt-6 w-full">
          <div className="relative isolate w-full overflow-hidden rounded-[22px] max-md:h-[min(128vw,calc(100svh-250px))] md:aspect-video bg-black shadow-[0_50px_120px_-40px_rgba(0,0,0,.9)] ring-1 ring-white/10">
            <img src="/art/still.webp" alt="A llama on a hillside at sunset: the film the friends are watching" className="kb absolute inset-0 h-full w-full object-cover max-md:object-[95%_50%]" loading="lazy" />
            <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[55%] bg-gradient-to-t from-black/55 to-transparent md:hidden" />
            <div data-flash className="pointer-events-none invisible absolute inset-0 bg-white opacity-0" />
            <div data-dim className="pointer-events-none invisible absolute inset-0 bg-black opacity-0" />

            {['3', '2', '1'].map((n) => (
              <span key={n} data-count={n} className="pointer-events-none invisible absolute inset-0 flex items-center justify-center text-[clamp(80px,14vw,180px)] font-semibold tracking-[-0.06em] text-cream opacity-0">{n}</span>
            ))}

            <div data-pause className="pointer-events-none invisible absolute inset-0 flex max-md:bottom-[250px] flex-col items-center justify-center gap-3 opacity-0">
              <span className="flex h-16 w-16 items-center justify-center rounded-full bg-cream/95 text-ink"><svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg></span>
              <span className="bubble"><Face kind="penguin" size={36} />Paused by <b style={{ color: CAST.amine.ink }}>Amine</b></span>
            </div>

            <div data-credits className="pointer-events-none invisible absolute inset-0 flex max-md:bottom-[154px] flex-col items-center justify-center opacity-0">
              <p className="eyebrow text-mist">Watched together by</p>
              <ul className="mt-5 grid grid-cols-2 gap-x-10 gap-y-2.5 sm:grid-cols-3">
                {MEMBERS.map((w) => (
                  <li key={w} className="flex items-center gap-2.5">
                    <Face kind={CAST[w].kind} mood="happy" size={28} />
                    <span className="leading-tight"><span className="block text-[15px] font-semibold">{CAST[w].name}</span><span className="tc">{CAST[w].city}</span></span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="pointer-events-none absolute right-4 top-4 flex flex-col items-end gap-2">
              <span data-chip="lost" className="bubble invisible opacity-0"><Face kind="cloud" mood="sad" size={36} />Rania lost connection</span>
              <span data-chip="back" className="bubble invisible opacity-0"><span className="h-2 w-2 rounded-full bg-mint" />Rania caught up</span>
              <span data-chip="late" className="bubble invisible opacity-0"><Face kind="ghost" size={36} />Sami joined at the same second</span>
            </div>

            <button data-skip type="button" tabIndex={-1} aria-hidden="true" className="pointer-events-none invisible absolute bottom-[74px] right-5 rounded-full bg-ink/80 max-md:bottom-[214px] max-md:right-4 px-4 py-2 text-[14px] font-semibold text-cream opacity-0 ring-1 ring-white/15 backdrop-blur">Skip intro ⟶</button>

            {/* The room's controls along the bottom. */}
            <div className="absolute inset-x-3 bottom-3 flex items-center gap-3 rounded-2xl bg-ink/80 px-3 py-2.5 max-md:flex-wrap max-md:gap-y-2 max-md:px-3.5 ring-1 ring-white/10 backdrop-blur-xl">
              <div className="flex items-center gap-1.5 max-md:order-last max-md:w-full max-md:gap-2">
                {MEMBERS.map((w) => (
                  <span key={w} data-member={w} className="relative inline-flex">
                    <Face kind={CAST[w].kind} mood="happy" size={36} label={CAST[w].name} />
                    {/* Reactions rise from the friend who made them. */}
                    {REACTS[w] && <span data-react={REACTS[w]![0]} aria-hidden="true" className="invisible absolute bottom-full left-1/2 -ml-[22px] opacity-0"><Face kind={CAST[w].kind} mood={REACTS[w]![1]} size={44} /></span>}
                  </span>
                ))}
              </div>
              <span data-tc className="tc md:ml-auto max-md:text-[11px]">0:00:00 / 1:52:00</span>
              <span className="h-1 w-[28%] overflow-hidden max-md:w-auto max-md:flex-1 rounded-full bg-white/15"><span data-seek className="block h-full origin-left rounded-full bg-amber" style={{ transform: 'scaleX(0)' }} /></span>
            </div>
          </div>

          {/* The chat, over the picture. */}
          <div className="pointer-events-none absolute bottom-[104px] left-3 h-[200px] md:bottom-[84px] md:left-5">
            {CHAT.map((m, i) => (
              <p key={i} data-msg className="bubble invisible absolute bottom-0 left-0 opacity-0">
                <Face kind={CAST[m.who].kind} mood={m.mood || 'happy'} size={36} /><b style={{ color: CAST[m.who].ink }}>{CAST[m.who].name}</b> {m.text}
              </p>
            ))}
          </div>
        </div>
        </div>
      </div>
    </section>
  );
}
