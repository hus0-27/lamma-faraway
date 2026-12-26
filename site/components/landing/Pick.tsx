'use client';
import { useRef } from 'react';
import { CAST, type Mood, type Who } from '@/lib/faces';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { playhead } from './playhead';
import { SectionHead } from './SectionHead';

const POSTERS = [
  { id: 'lighthouse', title: 'Keeper' },
  { id: 'robot', title: 'Glow' },
  { id: 'caravan', title: 'Caravan' },
  { id: 'poster', title: 'The Long Ridge' },
  { id: 'moon', title: 'Earthrise' },
  { id: 'ghosts', title: 'Haunt Hill' },
  { id: 'bike', title: 'Neon Rain' },
];
const WIN = 3;
const WHO: Who[] = ['hussam', 'yacine', 'rania', 'amine', 'lina', 'sami'];
// First everyone votes their own way; then the room comes round to the llama.
const FIRST: Record<Who, number> = { hussam: 2, yacine: 0, rania: 3, amine: 1, lina: 4, sami: 3 };

// The scene is a ten-beat story, played by the scroll. Votes land one by one…
const VOTE_AT = WHO.map((_, k) => 0.8 + k * 0.7);
const ROUND = 5.9; // …then the others come round…
const WON = 8.3; //  …and the film is chosen.
// Where the story may rest when the scroll does, never with a vote in the air:
// so what we watching? · two votes · four votes · all six · the room has come round · chosen
const RESTS = [0.7, 2.2, 3.6, 5.6, 8.28, 9.9];
const PACE = 1.25; // how much quicker than the evening it plays: a vote takes about a second
const SAY: { who: Who; text: string; mood?: Mood; at: number }[] = [
  { who: 'yacine', text: 'so what we watching?', at: 0.15 },
  { who: 'amine', text: 'Glow. trust me', at: 3.0 },
  { who: 'rania', text: 'the llama one. obviously', mood: 'adore', at: 5.2 },
  { who: 'yacine', text: 'ok fine. llama', mood: 'laugh', at: 6.6 },
];

const LAYOUT = {
  wide: { w: 184, h: 262, gap: 150, tilt: 6.5, drop: 20, top: 84, faces: 58, token: 22, status: 474, stage: 500, need: 1170 },
  // Upright tablets: the posters overlap a little more, so the same shelf fits the width at a larger scale.
  tall: { w: 184, h: 262, gap: 116, tilt: 6.5, drop: 20, top: 84, faces: 58, token: 22, status: 474, stage: 500, need: 966 },
  narrow: { w: 96, h: 137, gap: 44, tilt: 6, drop: 9, top: 62, faces: 46, token: 20, status: 278, stage: 304, need: 404 },
};

export function Pick() {
  const root = useRef<HTMLElement>(null);

  useGSAP(() => {
    const el = root.current!;
    const shelf = el.querySelector<HTMLElement>('[data-shelf]')!;
    const stage = el.querySelector<HTMLElement>('[data-stage]')!;
    const scene = el.querySelector<HTMLElement>('[data-scene]')!;
    const status = el.querySelector<HTMLElement>('[data-status]')!;

    const mm = gsap.matchMedia();
    // `still` is only here so that a narrow window with reduced motion matches something: matchMedia skips the scene otherwise.
    mm.add({ wide: MQ.wide, tall: MQ.tall, motion: MQ.motion, still: MQ.still }, (ctx) => {
      const { wide, tall, motion } = ctx.conditions as { wide: boolean; tall: boolean; motion: boolean };
      const L = tall ? LAYOUT.tall : wide ? LAYOUT.wide : LAYOUT.narrow;
      const posters = gsap.utils.toArray<HTMLElement>('[data-poster]');
      const lifts = gsap.utils.toArray<HTMLElement>('[data-lift]');
      const tokens = gsap.utils.toArray<HTMLElement>('[data-token]');
      const faces = gsap.utils.toArray<HTMLElement>('[data-voter]');
      const says = gsap.utils.toArray<HTMLElement>('[data-say]');
      const saysSmall = gsap.utils.toArray<HTMLElement>('[data-say-small]');

      const fan = (i: number) => ({ x: (i - WIN) * L.gap - L.w / 2, y: L.top + Math.abs(i - WIN) * L.drop, rotation: (i - WIN) * L.tilt });
      const faceAt = (j: number) => ({ x: (j - (WHO.length - 1) / 2) * L.faces - 20, y: 0 });
      const slot = (i: number, k: number, n: number) => ({ x: (i - WIN) * L.gap + (k - (n - 1) / 2) * L.token - L.token / 2, y: L.top + Math.abs(i - WIN) * L.drop + L.h + 14 });

      // The whole scene shrinks to fit whatever room the window leaves under the heading.
      const fit = () => {
        const r = stage.getBoundingClientRect();
        const s = Math.min(1.12, r.height / L.stage, r.width / L.need);
        gsap.set(scene, { scale: s, y: Math.max(0, (r.height - L.stage * s) * 0.35), transformOrigin: '0 0' });
      };
      fit();
      window.addEventListener('resize', fit);

      gsap.set(posters, { width: L.w, height: L.h });
      gsap.set(status, { xPercent: -50, y: L.status });
      faces.forEach((f, j) => gsap.set(f, faceAt(j)));

      const counts: Record<number, number> = {};
      WHO.forEach((w) => { counts[FIRST[w]] = (counts[FIRST[w]] || 0) + 1; });
      const seen: Record<number, number> = {};
      const firstSlots = WHO.map((w) => { const i = FIRST[w]; const k = (seen[i] = (seen[i] || 0) + 1) - 1; return slot(i, k, counts[i]); });
      const finalSlots = WHO.map((_, k) => slot(WIN, k, WHO.length));
      const others = lifts.filter((_, i) => i !== WIN);

      if (!motion) {
        posters.forEach((p, i) => gsap.set(p, fan(i)));
        gsap.set(others, { filter: 'brightness(.55) saturate(.7)' });
        gsap.set(lifts[WIN], { scale: 1.07, y: -8 });
        tokens.forEach((t, k) => gsap.set(t, { ...finalSlots[k], autoAlpha: 1 }));
        gsap.set([says, saysSmall[saysSmall.length - 1], '[data-winner]'], { autoAlpha: 1 });
        status.textContent = 'The Long Ridge it is · 6 of 6';
        status.dataset.won = '1';
        return () => window.removeEventListener('resize', fit);
      }

      // Arriving: the faces turn up and the films are dealt onto the shelf.
      posters.forEach((p) => gsap.set(p, { x: -L.w / 2, y: L.top + 50, rotation: gsap.utils.random(-8, 8), autoAlpha: 0 }));
      tokens.forEach((t, k) => gsap.set(t, { x: faceAt(k).x + 20 - L.token / 2, y: 20 - L.token / 2, scale: 1.5, autoAlpha: 0 }));
      gsap.timeline({ scrollTrigger: { trigger: shelf, start: 'top 72%', once: true } })
        .from(faces, { y: 14, autoAlpha: 0, duration: 0.5, stagger: 0.05, ease: 'back.out(1.8)' })
        .to(posters, { x: (i) => fan(i).x, y: (i) => fan(i).y, rotation: (i) => fan(i).rotation, autoAlpha: 1, duration: 1.1, ease: 'expo.out', stagger: { each: 0.06, from: 'center' } }, 0.1)
        .from(status, { autoAlpha: 0, duration: 0.4 }, 0.9);

      // Held on screen while the vote plays, forwards and back.
      const hold = ScrollTrigger.create({ trigger: shelf, start: 'top top', end: '+=190%', pin: true, anticipatePin: 1 });
      let told = '';
      const tell = () => {
        const t = tl.time();
        const cast = VOTE_AT.filter((v) => t >= v + 0.45).length;
        const text = t >= WON + 0.3 ? 'The Long Ridge it is · 6 of 6' : t >= ROUND + 0.3 ? 'the room is coming round' : cast ? `${cast} of 6 voted` : 'the room is voting';
        if (text === told) return;
        told = text; status.textContent = text; status.dataset.won = t >= WON + 0.3 ? '1' : '0';
      };
      const tl = gsap.timeline({ defaults: { ease: 'power2.inOut' }, onUpdate: tell });
      WHO.forEach((_, k) => {
        tl.to(faces[k], { keyframes: { scale: [1, 1.3, 1] }, duration: 0.5, ease: 'power1.inOut' }, VOTE_AT[k] - 0.1)
          .to(tokens[k], { autoAlpha: 1, duration: 0.1, ease: 'none' }, VOTE_AT[k])
          .to(tokens[k], { x: firstSlots[k].x, y: firstSlots[k].y, scale: 1, duration: 0.7 }, VOTE_AT[k]);
      });
      SAY.forEach((s, n) => {
        const pop = { autoAlpha: 1, y: 0, scale: 1, duration: 0.3, ease: 'back.out(1.6)' };
        tl.fromTo(says[n], { autoAlpha: 0, y: 10, scale: 0.96 }, pop, s.at)
          .fromTo(saysSmall[n], { autoAlpha: 0, y: 10, scale: 0.96 }, pop, s.at);
        // On a phone there is room for one line at a time.
        if (n) tl.to(saysSmall[n - 1], { autoAlpha: 0, y: -8, duration: 0.2, ease: 'none' }, s.at - 0.05);
      });
      tl.to(tokens, { x: (k) => finalSlots[k].x, y: (k) => finalSlots[k].y, duration: 0.6, stagger: 0.35 }, ROUND)
        .to(others, { filter: 'brightness(.5) saturate(.6)', duration: 0.5, ease: 'none' }, WON)
        .to(lifts[WIN], { scale: 1.07, y: -8, duration: 0.7, ease: 'back.out(1.6)' }, WON)
        .to(tokens, { y: '+=6', duration: 0.5 }, WON)
        .fromTo('[data-winner]', { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.4, ease: 'none' }, WON + 0.25)
        .to({}, { duration: RESTS[RESTS.length - 1] - WON - 0.7 });

      // Each beat is asked for a little early, so the film is chosen before the shelf scrolls away.
      const reel = gsap.timeline({ paused: true }).add(tl.timeScale(PACE));
      const stop = playhead(reel, RESTS.map((t) => t / PACE), () => Math.min(1, hold.progress * 1.2));
      return () => { stop(); window.removeEventListener('resize', fit); };
    });
  }, { scope: root });

  const bubble = (s: (typeof SAY)[number]) => (
    <><Face kind={CAST[s.who].kind} mood={s.mood} size={36} /><b style={{ color: CAST[s.who].ink }}>{CAST[s.who].name}</b> {s.text}</>
  );

  return (
    <section ref={root} id="how" className="relative">
      {/* On upright tablets the heading, the shelf and the message stay together in the middle, instead of leaving the lower half empty. */}
      <div data-shelf className="relative flex h-[100svh] flex-col overflow-hidden pb-5 pt-[clamp(76px,11svh,120px)] md:portrait:justify-center md:portrait:pt-16">
        <SectionHead n="01" kicker="the shelf" title="Everyone’s films, one shared shelf.">
          The films on each friend’s computer show up in the room. Everyone votes, and the room picks together.
        </SectionHead>

        {/* The room talking it over: beside the heading on wide screens, one line at a time under the shelf on small ones. */}
        <div className="pointer-events-none absolute top-[clamp(84px,12svh,132px)] z-30 hidden flex-col items-end gap-2 lg:landscape:flex" style={{ right: 'calc(max(0px, (100vw - 1200px) / 2) + clamp(20px, 4vw, 48px))' }}>
          {SAY.map((s, n) => <p key={n} data-say className="bubble invisible opacity-0">{bubble(s)}</p>)}
        </div>

        <div data-stage className="relative mt-[clamp(14px,3svh,36px)] min-h-0 flex-1 md:portrait:mt-[5svh] md:portrait:h-[calc(100vw*500/966)] md:portrait:max-h-[560px] md:portrait:flex-initial">
          <div data-scene className="absolute left-1/2 top-0 w-0">
            {WHO.map((w) => (
              <div key={w} data-voter className="absolute left-0 top-0">
                <Face kind={CAST[w].kind} mood="happy" size={40} label={CAST[w].name} />
              </div>
            ))}
            {POSTERS.map((p, i) => (
              <figure key={p.id} data-poster className="group absolute left-0 top-0 origin-bottom" style={{ zIndex: 10 - Math.abs(i - WIN) }}>
                <div data-lift className="h-full w-full origin-bottom will-change-transform">
                  <div className="relative h-full w-full transition-[translate] duration-200 ease-[cubic-bezier(.23,1,.32,1)] group-hover:-translate-y-2.5">
                    <div className="relative h-full w-full overflow-hidden rounded-[12px] bg-ink shadow-[0_24px_60px_-20px_rgba(0,0,0,.8)] ring-1 ring-white/10 md:rounded-[18px]">
                      <img src={`/art/p-${p.id}.webp`} alt={`Poster for ${p.title}`} className="h-full w-full object-cover" loading="lazy" />
                      {/* On the edge its neighbours leave uncovered. */}
                      <figcaption className={`absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 to-transparent px-2 pb-2 pt-8 text-[10px] font-semibold tracking-tight md:px-3 md:pb-2.5 md:text-[13px] ${i > WIN ? 'text-right max-md:pl-[50%] max-md:pr-1 max-md:leading-[1.15] max-md:[word-spacing:9em]' : ''}`}>{p.title}</figcaption>
                    </div>
                    {i === WIN && <span data-winner className="pointer-events-none invisible absolute inset-0 rounded-[12px] opacity-0 shadow-[0_0_0_3px_#FFB547,0_0_70px_rgba(255,181,71,.5)] md:rounded-[18px]" />}
                  </div>
                </div>
              </figure>
            ))}
            {WHO.map((w) => (
              <div key={w} data-token className="invisible absolute left-0 top-0 z-20 opacity-0">
                <Face kind={CAST[w].kind} mood={w === 'rania' ? 'adore' : 'happy'} size={22} className="rounded-full ring-2 ring-night max-md:!h-5 max-md:!w-5" />
              </div>
            ))}
            <p data-status data-won="0" className="tc absolute left-0 top-0 whitespace-nowrap transition-colors duration-200 data-[won=1]:!text-amber">the room is voting</p>
          </div>
        </div>

        <div className="pointer-events-none grid h-[52px] shrink-0 place-items-center md:portrait:mt-6 lg:landscape:hidden">
          {SAY.map((s, n) => <p key={n} data-say-small className="bubble invisible opacity-0 [grid-area:1/1]">{bubble(s)}</p>)}
        </div>
      </div>
    </section>
  );
}
