'use client';
import { useEffect, useRef, useState } from 'react';
import { CAST, type Kind, type Mood } from '@/lib/faces';
import { FILM, hms } from '@/lib/site';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { SectionHead } from './SectionHead';

const MOMENTS: { name: string; kind: Kind; mood: Mood; text: string; at: number; bg: string; x: number; y: number; r: number }[] = [
  { name: 'Yacine', kind: 'cat', mood: 'lol', text: 'cried laughing', at: 2472, bg: '#FF9DB4', x: 40, y: 70, r: -5 },
  { name: 'Rania', kind: 'cloud', mood: 'adore', text: 'pinned this scene', at: 3510, bg: '#8FCBFF', x: 210, y: 10, r: 3 },
  { name: 'Hussam', kind: 'llama', mood: 'smirk', text: 'called the twist', at: 3842, bg: '#FFC56A', x: 370, y: 92, r: -2 },
  { name: 'Amine', kind: 'penguin', mood: 'sob', text: 'is not crying', at: 4905, bg: '#7FE3BE', x: 540, y: 18, r: 4 },
  { name: 'Lina', kind: 'owl', mood: 'sus', text: 'doesn’t trust the brother', at: 5410, bg: '#FFE07A', x: 700, y: 84, r: -4 },
  { name: 'Sami', kind: 'ghost', mood: 'shook', text: 'jumped off the sofa', at: 5931, bg: '#F2EBDD', x: 860, y: 14, r: 3 },
  { name: 'everyone', kind: 'spark', mood: 'mindblown', text: 'lost it at the ending', at: 6598, bg: '#C9B5FF', x: 930, y: 150, r: -3 },
];
const LINE_Y = 420, LINE_X0 = 40, LINE_W = 1020;
const pinX = (at: number) => LINE_X0 + (at / FILM.length) * LINE_W;

export function Moments() {
  const root = useRef<HTMLElement>(null);
  const fitRef = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);

  useEffect(() => {
    const el = fitRef.current!;
    const ro = new ResizeObserver(() => setScale(Math.min(1, el.clientWidth / 1100)));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  // The scene's height follows its scale, so everything below it has moved: measure again.
  useEffect(() => { const id = requestAnimationFrame(() => ScrollTrigger.refresh()); return () => cancelAnimationFrame(id); }, [scale]);

  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      const cards = gsap.utils.toArray<HTMLElement>('[data-card]');
      const tl = gsap.timeline({ scrollTrigger: { trigger: '[data-board]', start: 'top 80%', end: 'bottom 45%', scrub: 0.8 } });
      tl.fromTo('[data-line]', { scaleX: 0 }, { scaleX: 1, duration: 0.25, ease: 'none' }, 0)
        .from('[data-pin]', { scale: 0, autoAlpha: 0, duration: 0.12, stagger: 0.05, ease: 'back.out(2)' }, 0.1);
      // Each moment lifts off its second on the film and opens into a note.
      cards.forEach((c, i) => {
        const m = MOMENTS[i];
        tl.fromTo(c, { x: pinX(m.at) - (m.x + 85), y: LINE_Y - (m.y + 60), scale: 0.18, rotation: 0, autoAlpha: 0 },
          { x: 0, y: 0, scale: 1, rotation: m.r, autoAlpha: 1, duration: 0.45, ease: 'power3.out' }, 0.35 + i * 0.07);
      });
      tl.fromTo('[data-last]', { autoAlpha: 0, y: 10 }, { autoAlpha: 1, y: 0, duration: 0.12 }, 0.95);
      gsap.utils.toArray<HTMLElement>('[data-item]').forEach((li) => {
        gsap.from(li, { x: 24, autoAlpha: 0, duration: 0.7, scrollTrigger: { trigger: li, start: 'top 88%', once: true } });
      });
    });
    mm.add(MQ.still, () => { gsap.set('[data-last]', { autoAlpha: 1 }); });
  }, { scope: root });

  return (
    <section ref={root} className="relative overflow-hidden py-[16vh]">
      <SectionHead n="05" kicker="moments" title="Reactions stay pinned to the second they happened.">
        Laughs, gasps and pinned scenes stay on the film’s timeline. Open it next week and every one is still there.
      </SectionHead>

      <div ref={fitRef} data-board className="relative mx-auto mt-14 hidden w-full max-w-[1240px] px-4 md:block md:px-10" style={{ height: 520 * scale }}>
        <div className="absolute left-1/2 top-0 h-[520px] w-[1100px] origin-top" style={{ transform: `translateX(-50%) scale(${scale})` }}>
          {MOMENTS.map((m) => (
            <article key={m.text} data-card className="absolute flex w-[170px] flex-col gap-2 rounded-[18px] p-3.5 text-ink shadow-[0_24px_50px_-24px_rgba(0,0,0,.9)]" style={{ left: m.x, top: m.y, background: m.bg, transform: `rotate(${m.r}deg)` }}>
              <Face kind={m.kind} mood={m.mood} size={42} />
              <p className="text-[15px] font-semibold leading-tight">{m.name} <span className="font-normal">{m.text}</span></p>
              <p className="font-mono text-[11px] opacity-70">{hms(m.at)}</p>
            </article>
          ))}

          <div className="absolute" style={{ left: LINE_X0, top: LINE_Y, width: LINE_W }}>
            <div data-line className="h-[3px] origin-left rounded-full bg-gradient-to-r from-amber via-amber to-amber/40" />
            {MOMENTS.map((m) => (
              <span key={m.text} data-pin className="absolute -top-[15px] -ml-[16px] rounded-full ring-2 ring-night" style={{ left: pinX(m.at) - LINE_X0 }}>
                <Face kind={m.kind} mood={m.mood} size={32} />
              </span>
            ))}
            <div className="mt-6 flex justify-between"><span className="tc">0:00:00</span><span className="tc">The Long Ridge · {hms(FILM.length)}</span></div>
          </div>

          <p data-last className="bubble invisible absolute left-1/2 top-[300px] -translate-x-1/2 opacity-0"><Face kind="cat" mood="lol" size={24} /><b style={{ color: CAST.yacine.ink }}>Yacine</b> pin that, I can’t breathe</p>
        </div>
      </div>

      {/* On phones: the evening's notes down a timeline. */}
      <ol data-list className="relative mx-6 mt-10 space-y-4 border-l-2 border-amber/60 pl-6 md:hidden">
        {MOMENTS.map((m) => (
          <li key={m.text} data-item className="relative">
            <span className="absolute -left-[39px] top-3 rounded-full ring-4 ring-night"><Face kind={m.kind} mood={m.mood} size={26} /></span>
            <article className="rounded-[18px] p-4 text-ink" style={{ background: m.bg }}>
              <p className="text-[16px] font-semibold leading-snug">{m.name} <span className="font-normal">{m.text}</span></p>
              <p className="mt-1 font-mono text-[11px] opacity-70">{hms(m.at)}</p>
            </article>
          </li>
        ))}
      </ol>
    </section>
  );
}
