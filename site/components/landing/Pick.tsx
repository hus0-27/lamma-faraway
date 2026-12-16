'use client';
import { useRef } from 'react';
import { CAST, type Who } from '@/lib/faces';
import { Face } from '../Face';
import { gsap, MQ, useGSAP } from './gsap';
import { SectionHead } from './SectionHead';

const POSTERS = [
  { id: 'lighthouse', src: '024084339a29932de6d1604fd41bcebc', title: 'Keeper' },
  { id: 'robot', src: '8de3317802e11d004a8db89b29d3a191', title: 'Glow' },
  { id: 'caravan', src: '7fa759e5fb25bdc4d3d1efa5df7b6b73', title: 'Caravan' },
  { id: 'llama', src: '4bb9c386e3b158fd9f58b8a9b8a9d8f1', title: 'The Long Ridge' },
  { id: 'moon', src: 'ac0805314308caab2ff3491b564e88ba', title: 'Earthrise' },
  { id: 'ghosts', src: 'ccda6cee9369c8f28528a31acf1c00be', title: 'Haunt Hill' },
  { id: 'bike', src: 'c86314285cb66e8bdfe0920f87b4460f', title: 'Neon Rain' },
];
const WIN = 3;
const WHO: Who[] = ['hussam', 'yacine', 'rania', 'amine', 'lina', 'sami'];
// First everyone votes their own way; then the room comes round to the llama.
const FIRST: Record<Who, number> = { hussam: 2, yacine: 0, rania: 3, amine: 1, lina: 4, sami: 3 };

const LAYOUT = {
  wide: { w: 184, h: 262, gap: 150, tilt: 6.5, drop: 20, top: 120, faces: 56, stage: 520 },
  narrow: { w: 96, h: 137, gap: 44, tilt: 6, drop: 9, top: 70, faces: 46, stage: 330 },
};

export function Pick() {
  const root = useRef<HTMLElement>(null);

  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add({ wide: MQ.wide, motion: MQ.motion }, (ctx) => {
      const { wide, motion } = ctx.conditions as { wide: boolean; motion: boolean };
      const L = wide ? LAYOUT.wide : LAYOUT.narrow;
      const posters = gsap.utils.toArray<HTMLElement>('[data-poster]');
      const tokens = gsap.utils.toArray<HTMLElement>('[data-token]');
      const faces = gsap.utils.toArray<HTMLElement>('[data-voter]');

      const fan = (i: number) => ({ x: (i - WIN) * L.gap - L.w / 2, y: L.top + Math.abs(i - WIN) * L.drop, rotation: (i - WIN) * L.tilt });
      const faceAt = (j: number) => ({ x: (j - (WHO.length - 1) / 2) * L.faces - 20, y: 0 });
      const slot = (i: number, k: number, n: number) => ({ x: (i - WIN) * L.gap + (k - (n - 1) / 2) * 22 - 11, y: L.top + Math.abs(i - WIN) * L.drop + L.h + 14 });

      gsap.set(posters, { width: L.w, height: L.h });
      gsap.set('[data-stage]', { height: L.stage });
      faces.forEach((f, j) => gsap.set(f, faceAt(j)));

      const counts: Record<number, number> = {};
      WHO.forEach((w) => { counts[FIRST[w]] = (counts[FIRST[w]] || 0) + 1; });
      const seen: Record<number, number> = {};
      const firstSlots = WHO.map((w) => { const i = FIRST[w]; const k = (seen[i] = (seen[i] || 0) + 1) - 1; return slot(i, k, counts[i]); });
      const finalSlots = WHO.map((_, k) => slot(WIN, k, WHO.length));

      if (!motion) {
        posters.forEach((p, i) => gsap.set(p, { ...fan(i), ...(i === WIN ? { scale: 1.08, y: fan(i).y - 18 } : { filter: 'brightness(.55) saturate(.7)' }) }));
        tokens.forEach((t, k) => gsap.set(t, { ...finalSlots[k], autoAlpha: 1 }));
        gsap.set('[data-say]', { autoAlpha: 1 });
        gsap.set('[data-winner]', { autoAlpha: 1 });
        return;
      }

      posters.forEach((p) => gsap.set(p, { x: -L.w / 2, y: L.top + 60, rotation: gsap.utils.random(-8, 8), autoAlpha: 0 }));
      tokens.forEach((t, k) => gsap.set(t, { x: faceAt(k).x + 9, y: 9, scale: 1.6, autoAlpha: 0 }));

      const tl = gsap.timeline({ scrollTrigger: { trigger: '[data-stage]', start: 'top 72%', once: true } });
      tl.from(faces, { y: 14, autoAlpha: 0, duration: 0.5, stagger: 0.05, ease: 'back.out(1.8)' })
        .to(posters, { x: (i) => fan(i).x, y: (i) => fan(i).y, rotation: (i) => fan(i).rotation, autoAlpha: 1, duration: 1.1, ease: 'expo.out', stagger: { each: 0.06, from: 'center' } }, 0.1)
        .fromTo('[data-say="1"]', { autoAlpha: 0, y: 10, scale: 0.96 }, { autoAlpha: 1, y: 0, scale: 1, duration: 0.45, ease: 'back.out(1.6)' }, 0.5)
        // Everyone throws a vote.
        .to(tokens, {
          keyframes: { autoAlpha: [0, 1, 1], scale: [1.6, 1.15, 1] },
          x: (k) => firstSlots[k].x, y: (k) => firstSlots[k].y,
          duration: 0.75, ease: 'power3.inOut', stagger: 0.13,
        }, 1.0)
        .fromTo('[data-say="2"]', { autoAlpha: 0, y: 10, scale: 0.96 }, { autoAlpha: 1, y: 0, scale: 1, duration: 0.45, ease: 'back.out(1.6)' }, 2.1)
        // …and the room comes round.
        .to(tokens, { x: (k) => finalSlots[k].x, y: (k) => finalSlots[k].y, duration: 0.7, ease: 'power3.inOut', stagger: 0.07 }, 2.7)
        .to(posters.filter((_, i) => i !== WIN), { filter: 'brightness(.5) saturate(.6)', duration: 0.6, ease: 'power2.out' }, 2.9)
        .to(posters[WIN], { scale: 1.08, y: fan(WIN).y - 18, duration: 0.8, ease: 'back.out(1.5)' }, 2.95)
        .fromTo('[data-winner]', { autoAlpha: 0, y: 8 }, { autoAlpha: 1, y: 0, duration: 0.4 }, 3.25);
    });
  }, { scope: root });

  return (
    <section ref={root} id="how" className="relative overflow-hidden py-[16vh]">
      <SectionHead n="01" kicker="the shelf" title="Everyone’s films, one shared shelf." center>
        The films on each friend’s computer show up in the room. Everyone votes, and the room picks together.
      </SectionHead>

      <div data-stage className="relative mx-auto mt-14 w-full max-w-[1240px]" style={{ height: LAYOUT.wide.stage }}>
        <div className="absolute left-1/2 top-0 h-full w-0">
          {WHO.map((w) => (
            <div key={w} data-voter className="absolute left-0 top-0 flex flex-col items-center gap-1">
              <Face kind={CAST[w].kind} mood="happy" size={40} label={CAST[w].name} />
            </div>
          ))}
          {POSTERS.map((p, i) => (
            <figure key={p.id} data-poster className="group absolute left-0 top-0 origin-bottom overflow-hidden rounded-[18px] bg-ink shadow-[0_24px_60px_-20px_rgba(0,0,0,.8)] ring-1 ring-white/10" style={{ zIndex: 10 - Math.abs(i - WIN) }}>
              <img src={`/b/${p.src}.webp`} alt={`Poster for ${p.title}`} className="h-full w-full object-cover" loading="lazy" />
              <figcaption className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 to-transparent px-3 pb-2.5 pt-8 text-[13px] font-semibold tracking-tight">{p.title}</figcaption>
              {i === WIN && <span data-winner className="invisible absolute inset-0 rounded-[18px] opacity-0 ring-[3px] ring-amber shadow-[0_0_60px_rgba(255,181,71,.45)]" />}
            </figure>
          ))}
          {WHO.map((w) => (
            <div key={w} data-token className="invisible absolute left-0 top-0 z-20 opacity-0">
              <Face kind={CAST[w].kind} mood={w === 'rania' ? 'adore' : 'happy'} size={22} className="rounded-full ring-2 ring-night" />
            </div>
          ))}
        </div>

        <div className="pointer-events-none absolute inset-x-0 bottom-0 flex flex-col items-center gap-2 md:inset-x-auto md:bottom-auto md:left-6 md:top-[150px] md:items-start lg:left-10">
          <p data-say="1" className="bubble invisible opacity-0"><Face kind="cat" size={24} /><b style={{ color: CAST.yacine.ink }}>Yacine</b> so what we watching?</p>
          <p data-say="2" className="bubble invisible opacity-0"><Face kind="cloud" mood="adore" size={24} /><b style={{ color: CAST.rania.ink }}>Rania</b> the llama one. obviously</p>
        </div>
      </div>
    </section>
  );
}
