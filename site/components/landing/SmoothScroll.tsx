'use client';
import { useEffect } from 'react';
import Lenis from 'lenis';
import { gsap, ScrollTrigger } from './gsap';

/** Lenis drives the page's scroll; GSAP's ticker drives Lenis, so scenes and scroll share one clock. */
export function SmoothScroll() {
  useEffect(() => {
    // Pictures arriving late change heights; measure the scenes again once everything is in.
    const settle = () => ScrollTrigger.refresh();
    if (document.readyState === 'complete') requestAnimationFrame(settle); else window.addEventListener('load', settle, { once: true });
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const lenis = new Lenis({ lerp: 0.11, wheelMultiplier: 0.95 });
    lenis.on('scroll', ScrollTrigger.update);
    const tick = (t: number) => lenis.raf(t * 1000);
    gsap.ticker.add(tick);
    gsap.ticker.lagSmoothing(0);
    // In-page links glide instead of jumping.
    const onClick = (e: MouseEvent) => {
      const a = (e.target as HTMLElement).closest('a[href^="#"]') as HTMLAnchorElement | null;
      if (!a) return;
      const target = document.querySelector(a.getAttribute('href') || '');
      if (!target) return;
      e.preventDefault();
      // All the way back up is a long way: give it a little longer.
      lenis.scrollTo(target as HTMLElement, { duration: a.hash === '#top' ? 2.4 : 1.6, easing: (x) => 1 - Math.pow(1 - x, 4) });
    };
    document.addEventListener('click', onClick);
    return () => { document.removeEventListener('click', onClick); gsap.ticker.remove(tick); lenis.destroy(); };
  }, []);
  return null;
}
