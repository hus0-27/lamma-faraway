'use client';
import { useEffect, useRef, useState } from 'react';
import { CAST, type Kind, type Mood } from '@/lib/faces';
import { FILM, hms } from '@/lib/site';
import { Face } from '../Face';
import { gsap, MQ, ScrollTrigger, useGSAP } from './gsap';
import { SectionHead } from './SectionHead';

// `x`, `y`: a note's place on the wide board. `tx`, `ty`: its place on the board of an upright tablet, in two rows.
const MOMENTS: { name: string; kind: Kind; mood: Mood; text: string; at: number; bg: string; x: number; y: number; tx: number; ty: number; r: number }[] = [
  { name: 'Yacine', kind: 'cat', mood: 'lol', text: 'cried laughing', at: 2472, bg: '#FF9DB4', x: 30, y: 64, tx: 6, ty: 52, r: -5 },
  { name: 'Rania', kind: 'cloud', mood: 'adore', text: 'pinned this scene', at: 3510, bg: '#8FCBFF', x: 196, y: 6, tx: 196, ty: 6, r: 3 },
  { name: 'Hussam', kind: 'llama', mood: 'smirk', text: 'called the twist', at: 3842, bg: '#FFC56A', x: 362, y: 84, tx: 386, ty: 66, r: -2 },
  { name: 'Amine', kind: 'penguin', mood: 'sob', text: 'is not crying', at: 4905, bg: '#7FE3BE', x: 528, y: 12, tx: 574, ty: 14, r: 4 },
  { name: 'Lina', kind: 'owl', mood: 'sus', text: 'doesn’t trust the brother', at: 5410, bg: '#FFE07A', x: 694, y: 78, tx: 150, ty: 236, r: -4 },
  { name: 'Sami', kind: 'ghost', mood: 'shook', text: 'jumped off the sofa', at: 5931, bg: '#F2EBDD', x: 860, y: 8, tx: 362, ty: 262, r: 3 },
  { name: 'everyone', kind: 'spark', mood: 'mindblown', text: 'lost it at the ending', at: 6598, bg: '#C9B5FF', x: 900, y: 178, tx: 566, ty: 226, r: -3 },
];
const CARD_W = 180;
/** The two boards the notes are pinned to: their size, and where the film's line runs. `max` is how far a board may grow. */
const BOARD = {
  wide: { w: 1100, h: 480, lineX: 40, lineY: 400, lineW: 1020, lastX: 250, lastY: 262, max: 1 },
  tall: { w: 760, h: 604, lineX: 10, lineY: 524, lineW: 740, lastX: 10, lastY: 436, max: 1.2 },
};
const pinX = (at: number, b: (typeof BOARD)['wide']) => b.lineX + (at / FILM.length) * b.lineW;

export function Moments() {
  const root = useRef<HTMLElement>(null);
  const fitRef = useRef<HTMLDivElement>(null);
  const [{ scale, tall }, setFit] = useState({ scale: 1, tall: false });
  const B = tall ? BOARD.tall : BOARD.wide;
  const [hot, setHot] = useState<number | null>(null);   // under the pointer or focused
  const [open, setOpen] = useState<number | null>(null); // brought to the front

  useEffect(() => {
    const el = fitRef.current!;
    const ro = new ResizeObserver(() => {
      const tall = window.matchMedia(MQ.tall).matches, b = tall ? BOARD.tall : BOARD.wide;
      setFit({ tall, scale: Math.min(b.max, el.clientWidth / b.w) });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  useEffect(() => { const id = requestAnimationFrame(() => ScrollTrigger.refresh()); return () => cancelAnimationFrame(id); }, [scale]);

  useGSAP(() => {
    const mm = gsap.matchMedia();
    // The pinned scene is for wide windows with motion; elsewhere the notes are simply laid out.
    mm.add({ wide: MQ.wide, tall: MQ.tall, motion: MQ.motion }, (ctx) => {
      const { wide, tall, motion } = ctx.conditions as { wide: boolean; tall: boolean; motion: boolean };
      const b = tall ? BOARD.tall : BOARD.wide;
      if (!motion) { gsap.set('[data-last]', { autoAlpha: 1 }); return; }
      if (!wide) {
        gsap.utils.toArray<HTMLElement>('[data-item]').forEach((li) => {
          gsap.from(li, { x: 24, autoAlpha: 0, duration: 0.7, scrollTrigger: { trigger: li, start: 'top 88%', once: true } });
        });
        return;
      }
      const cards = gsap.utils.toArray<HTMLElement>('[data-card]');
      // The page holds still until every note has landed, and a while longer for reading.
      const tl = gsap.timeline({ scrollTrigger: { trigger: '[data-hold]', start: 'top top', end: '+=190%', scrub: 0.7, pin: true, anticipatePin: 1 } });
      tl.fromTo('[data-line]', { scaleX: 0 }, { scaleX: 1, duration: 0.22, ease: 'none' }, 0)
        .from('[data-pin]', { scale: 0, autoAlpha: 0, duration: 0.1, stagger: 0.04, ease: 'back.out(2)' }, 0.08);
      // Each moment lifts off its second on the film and opens into a note.
      cards.forEach((c, i) => {
        const m = MOMENTS[i];
        tl.fromTo(c, { x: pinX(m.at, b) - ((tall ? m.tx : m.x) + CARD_W / 2), y: b.lineY - ((tall ? m.ty : m.y) + 60), scale: 0.16, rotation: 0, autoAlpha: 0 },
          { x: 0, y: 0, scale: 1, rotation: m.r, autoAlpha: 1, duration: 0.3, ease: 'power3.out' }, 0.3 + i * 0.07);
      });
      tl.fromTo('[data-last]', { autoAlpha: 0, y: 10 }, { autoAlpha: 1, y: 0, duration: 0.08 }, 1.02)
        // Nothing moves here: time to read, hover and open the notes.
        .to({}, { duration: 0.45 });
    });
  }, { scope: root });

  return (
    <section ref={root} className="relative overflow-x-clip">
      <div data-hold className="flex flex-col justify-center py-[14vh] md:min-h-[100svh] md:py-[9svh]">
        <SectionHead n="05" kicker="moments" title="Reactions stay pinned to the second they happened.">
          Laughs, gasps and pinned scenes stay on the film’s timeline. Open it next week and every one is still there.
        </SectionHead>

        <div className="col mt-10 hidden md:block"><div ref={fitRef} data-board className="relative" style={{ height: B.h * scale }} onPointerLeave={() => setHot(null)}>
          <div className="absolute left-0 top-0 origin-top-left" style={{ width: B.w, height: B.h, transform: `scale(${scale})` }}>
            {MOMENTS.map((m, i) => (
              <div key={m.text} data-card className="absolute" style={{ left: tall ? m.tx : m.x, top: tall ? m.ty : m.y, width: CARD_W, zIndex: open === i ? 30 : hot === i ? 20 : 1 }}>
                <button
                  type="button" aria-pressed={open === i} aria-label={`${m.name} ${m.text}, at ${hms(m.at)}`}
                  onPointerEnter={() => setHot(i)} onFocus={() => setHot(i)} onBlur={() => setHot(null)} onClick={() => setOpen(open === i ? null : i)}
                  className="flex w-full flex-col gap-2 rounded-[18px] p-4 text-left text-ink shadow-[0_24px_50px_-24px_rgba(0,0,0,.9)] outline-offset-4 transition-transform duration-200 ease-[cubic-bezier(.23,1,.32,1)] focus-visible:outline-2 focus-visible:outline-cream"
                  style={{ background: m.bg, transform: open === i ? 'translateY(-10px) scale(1.16)' : hot === i ? 'translateY(-8px) scale(1.04)' : 'none' }}
                >
                  <Face kind={m.kind} mood={m.mood} size={46} />
                  <span className="text-[15px] font-semibold leading-tight">{m.name} <span className="font-normal">{m.text}</span></span>
                  <span className="font-mono text-[11px] opacity-70">{hms(m.at)}</span>
                </button>
              </div>
            ))}

            <div className="absolute" style={{ left: B.lineX, top: B.lineY, width: B.lineW }}>
              <div data-line className="h-[3px] origin-left rounded-full bg-gradient-to-r from-amber via-amber to-amber/40" />
              {MOMENTS.map((m, i) => (
                <span key={m.text} data-pin className="absolute -top-[18px] -ml-[19px]" style={{ left: pinX(m.at, B) - B.lineX, zIndex: hot === i || open === i ? 5 : 1 }}>
                  <button
                    type="button" tabIndex={-1} aria-hidden="true" onPointerEnter={() => setHot(i)} onClick={() => setOpen(open === i ? null : i)}
                    className="block rounded-full ring-2 ring-night transition-[transform,box-shadow] duration-200 ease-[cubic-bezier(.23,1,.32,1)]"
                    style={hot === i || open === i ? { transform: 'scale(1.3) translateY(-3px)', boxShadow: '0 0 0 3px #FFB547, 0 0 24px rgba(255,181,71,.7)' } : undefined}
                  >
                    <Face kind={m.kind} mood={m.mood} size={38} />
                  </button>
                </span>
              ))}
              <div className="mt-7 flex justify-between"><span className="tc">0:00:00</span><span className="tc">The Long Ridge · {hms(FILM.length)}</span></div>
            </div>

            <p data-last className="bubble invisible absolute opacity-0" style={{ left: B.lastX, top: B.lastY }}><Face kind="cat" mood="lol" size={36} /><b style={{ color: CAST.yacine.ink }}>Yacine</b> pin that, I can’t breathe</p>
          </div>
        </div></div>

        {/* On phones: the evening's notes down a timeline. */}
        <ol data-list className="relative mx-6 mt-10 space-y-4 border-l-2 border-amber/60 pl-7 md:hidden">
          {MOMENTS.map((m) => (
            <li key={m.text} data-item className="relative">
              <span className="absolute -left-[48px] top-2 rounded-full ring-4 ring-night"><Face kind={m.kind} mood={m.mood} size={36} /></span>
              <article className="rounded-[18px] p-4 text-ink" style={{ background: m.bg }}>
                <p className="text-[16px] font-semibold leading-snug">{m.name} <span className="font-normal">{m.text}</span></p>
                <p className="mt-1 font-mono text-[11px] opacity-70">{hms(m.at)}</p>
              </article>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
