'use client';
import type { AnimationItem } from 'lottie-web';
import { useEffect, useRef } from 'react';

// Hesoken's cat (24 fps), asleep on the strip's top edge. Touch it and it wakes, looks about, gets its tail caught, sulks,
// and goes back to sleep. Frames as mapped in the hesoken repo's lib/cat-frames.ts.
const NAP: [number, number] = [400, 448]; // a seamless loop
const WAKE: [number, number][] = [[153, 207], [207, 232], [232, 239], [239, 290]];

export function WakeCat({ className, label }: { className: string; label: string }) {
  const box = useRef<HTMLDivElement>(null);
  const wake = useRef(() => {});

  useEffect(() => {
    const el = box.current!;
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    let anim: AnimationItem | undefined, gone = false, seen = false, asked = false;
    let queue: [number, number][] = [];

    const play = () => { if (!anim || still) return; if (seen && !document.hidden) anim.play(); else anim.pause(); };
    const nap = () => { if (!anim) return; anim.loop = true; anim.playSegments(NAP, true); };
    const step = () => {
      const next = queue.shift();
      if (!next) { nap(); return; }
      anim!.loop = false;
      anim!.playSegments(next, true);
    };
    const load = async () => {
      asked = true;
      const [{ default: lottie }, animationData] = await Promise.all([
        import('lottie-web/build/player/lottie_light'),
        fetch('/hesoken/cat-perch.json').then((r) => r.json()),
      ]);
      if (gone) return;
      const host = document.createElement('div'); // lottie empties its container when destroyed
      host.style.cssText = 'width:100%;height:100%';
      el.replaceChildren(host);
      anim = lottie.loadAnimation({ container: host, renderer: 'svg', loop: false, autoplay: false, animationData });
      anim.addEventListener('DOMLoaded', () => {
        if (still) { anim!.goToAndStop(NAP[0], true); return; }
        // After lottie has finished with its own event, so the next segment isn't lost.
        anim!.addEventListener('complete', () => queueMicrotask(() => { if (!gone) step(); }));
        nap();
        play();
        wake.current = () => { if (queue.length || !anim!.loop) return; queue = [...WAKE]; step(); };
      });
    };

    // The player and the drawing are only fetched as the page's end comes near, and rest off screen.
    const near = new IntersectionObserver(([e]) => { if (e.isIntersecting && !asked) load().catch(() => {}); }, { rootMargin: '1200px 0px' });
    const view = new IntersectionObserver(([e]) => { seen = e.isIntersecting; play(); });
    near.observe(el); view.observe(el);
    document.addEventListener('visibilitychange', play);
    return () => { gone = true; near.disconnect(); view.disconnect(); document.removeEventListener('visibilitychange', play); anim?.destroy(); };
  }, []);

  const onWake = () => wake.current();
  return <button type="button" className={className} aria-label={label} onPointerEnter={onWake} onFocus={onWake} onClick={onWake}><div ref={box} aria-hidden="true" /></button>;
}
