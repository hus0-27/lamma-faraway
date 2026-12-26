'use client';
import Link from 'next/link';
import { useRef } from 'react';
import { LogoMark } from '../Logo';
import { gsap, ScrollTrigger, useGSAP } from './gsap';

export function Nav({ href, label, onStart }: { href: string; label: string; onStart: () => void }) {
  const ref = useRef<HTMLElement>(null);
  useGSAP(() => {
    const el = ref.current!;
    // Out of the way while reading down, back the moment you scroll up.
    const show = gsap.quickTo(el, 'yPercent', { duration: 0.45, ease: 'expo.out' });
    ScrollTrigger.create({
      start: 0, end: 'max',
      onUpdate: (self) => {
        const y = self.scroll();
        el.dataset.solid = y > 80 ? '1' : '0';
        show(self.direction === 1 && y > 400 ? -130 : 0);
      },
    });
  }, []);
  return (
    <header ref={ref} data-solid="0" className="group fixed inset-x-0 top-0 z-50">
      <div className="mx-auto mt-3 flex h-14 max-w-[1240px] items-center justify-between rounded-full px-3 pl-4 transition-[background-color,box-shadow,backdrop-filter] duration-300 group-data-[solid=1]:bg-ink/70 group-data-[solid=1]:shadow-[0_8px_30px_-12px_rgba(0,0,0,.6),inset_0_0_0_1px_rgba(255,255,255,.06)] group-data-[solid=1]:backdrop-blur-xl sm:mx-4 xl:mx-auto">
        <Link href="/" prefetch={false} className="tap flex items-center gap-2.5 text-[17px] font-semibold tracking-tight text-cream" aria-label="Lamma Faraway, home">
          <LogoMark size={30} color="#FFB547" /> Lamma
        </Link>
        <nav className="flex items-center gap-1 text-[14px] font-medium text-mist">
          <a href="#how" className="tap press hidden rounded-full px-3.5 py-2 hover:text-cream sm:block">How it works</a>
          <Link href="/party" className="tap press rounded-full px-3.5 py-2 hover:text-cream">Party guide</Link>
          <a href={href} onClick={onStart} className="tap press btn-amber ml-1 rounded-full px-4 py-2 text-[14px] font-semibold">{label}</a>
        </nav>
      </div>
    </header>
  );
}
