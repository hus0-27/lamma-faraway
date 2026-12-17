'use client';
import { useRef } from 'react';
import { FILM, hms } from '@/lib/site';
import { gsap, ScrollTrigger, useGSAP } from './gsap';

/**
 * The film's timeline, down the left edge of the story: it fills as you read, and its head
 * carries the film's time, the way a seek bar does. Hidden on small screens.
 */
export function Spine() {
  const root = useRef<HTMLDivElement>(null);
  useGSAP(() => {
    const el = root.current!;
    const fill = el.querySelector<HTMLElement>('[data-fill]')!;
    const head = el.querySelector<HTMLElement>('[data-playhead]')!;
    const time = el.querySelector<HTMLElement>('[data-time]')!;
    const setY = gsap.quickSetter(head, 'y', 'px');
    const holds = Array.from(document.querySelectorAll<HTMLElement>('#how [data-shelf], #evening [data-pin], [data-hold]'));
    let last = '';
    // Measured from the page itself on every scroll, so pinned scenes can't throw it off:
    // the head rides between 40% and 60% of the window as the story goes by.
    const update = () => {
      const r = el.getBoundingClientRect(), h = r.height, vh = window.innerHeight;
      const through = gsap.utils.clamp(0, 1, (vh * 0.4 - r.top) / Math.max(1, h - vh * 0.2));
      const y = through * h;
      fill.style.height = `${y}px`;
      setY(y);
      const text = hms(through * FILM.length);
      if (text !== last) { last = text; time.textContent = text; }
      // The head shows "pause" while a scene holds the page.
      head.dataset.held = holds.some((h) => h.style.position === 'fixed') ? '1' : '0';
    };
    ScrollTrigger.create({ start: 0, end: 'max', onUpdate: update, onRefresh: update });
    update();
  }, { scope: root });

  return (
    <div ref={root} aria-hidden="true" className="pointer-events-none absolute bottom-[40px] left-[30px] top-[40px] z-20 hidden w-[60px] min-[900px]:block">
      <span className="absolute left-[14px] top-0 h-full w-[2px] rounded bg-[rgba(242,235,221,.12)]" />
      <span data-fill className="absolute left-[14px] top-0 w-[2px] rounded bg-gradient-to-b from-[#FFB547] to-[#FF9ACB]" style={{ height: 0 }} />
      <div data-playhead data-held="0" className="group absolute left-0 top-[-15px] flex items-center gap-2.5 will-change-transform">
        <span className="flex h-[30px] w-[30px] items-center justify-center rounded-full bg-amber text-ink shadow-[0_0_0_5px_rgba(14,13,18,.9),0_0_24px_rgba(255,181,71,.5)]">
          <svg className="group-data-[held=1]:hidden" width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
          <svg className="hidden group-data-[held=1]:block" width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg>
        </span>
        <span data-time className="tc rounded-full bg-night/85 px-2 py-1 text-mist">0:00:00</span>
      </div>
    </div>
  );
}
