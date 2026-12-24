'use client';
import { useEffect, useRef, useState } from 'react';
import { LogoMark } from '../Logo';
import { liftCurtain } from './ready';

const LONGEST = 3500; // on a poor connection, start with what we have
const LEAVE = 420;

/**
 * The set warming up, while the opening's pictures come in. It is in the page's first HTML, so it shows before any script,
 * and it waits only for what the opening shows (`data-first` pictures and the fonts), never for the whole page.
 * If the pictures are already there it is gone before the logo has faded in. Without scripts, CSS takes it away.
 */
export function Splash() {
  const bar = useRef<HTMLSpanElement>(null);
  const [state, setState] = useState<'on' | 'leaving' | 'gone'>('on');

  useEffect(() => {
    let done = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    const leave = () => {
      if (done) return;
      done = true;
      liftCurtain();
      setState('leaving');
      timers.push(setTimeout(() => setState('gone'), LEAVE));
    };
    const pictures = Array.from(document.querySelectorAll<HTMLImageElement>('img[data-first]'));
    const waits: Promise<unknown>[] = [document.fonts.ready, ...pictures.map((p) => p.decode().catch(() => {}))];
    let here = 0;
    waits.forEach((w) => w.then(() => { here++; if (bar.current) bar.current.style.transform = `translateX(${(here / waits.length) * 66}%)`; }));
    Promise.all(waits).then(leave);
    timers.push(setTimeout(leave, LONGEST));
    return () => timers.forEach(clearTimeout);
  }, []);

  if (state === 'gone') return null;
  return (
    <div className="splash" data-state={state} role="status" aria-label="Loading">
      <div className="splash-set">
        <LogoMark size={104} color="#FFB547" />
        <span className="splash-bar"><span><span ref={bar} /></span></span>
      </div>
    </div>
  );
}
