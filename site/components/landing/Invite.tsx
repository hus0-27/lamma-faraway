'use client';
import { useRef } from 'react';
import { SITE } from '@/lib/site';
import { Face } from '../Face';
import { InviteTicket } from '../InviteTicket';
import { gsap, MQ, useGSAP } from './gsap';
import { SectionHead } from './SectionHead';

export function Invite() {
  const root = useRef<HTMLElement>(null);
  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      const tl = gsap.timeline({ scrollTrigger: { trigger: '[data-ticket-wrap]', start: 'top 75%', once: true } });
      tl.from('[data-ticket-wrap]', { y: 80, rotation: 4, autoAlpha: 0, duration: 1.2, ease: 'expo.out' })
        .from('[data-perf]', { drawSVG: '0%', duration: 0.9, ease: 'power2.inOut' }, 0.45)
        .to('[data-stub]', { x: -14, rotation: -2.5, transformOrigin: '100% 100%', duration: 0.5, ease: 'back.out(2)' }, 1.15)
        .fromTo('[data-youin]', { autoAlpha: 0, scale: 0.8, y: 10 }, { autoAlpha: 1, scale: 1, y: 0, duration: 0.5, ease: 'back.out(2)' }, 1.35)
        .from('[data-link]', { y: 12, autoAlpha: 0, duration: 0.6 }, 1.4);
    });
    mm.add(MQ.still, () => gsap.set('[data-youin]', { autoAlpha: 1 }));
  }, { scope: root });

  const host = SITE.replace(/^https?:\/\//, '');
  return (
    <section ref={root} className="relative overflow-hidden py-[16vh]">
      <SectionHead n="06" kicker="the invite" title="Copy one link. Your friends are in." center>
        Lamma turns the room into a link with the film on it. It looks like a ticket in any chat, and opening it shows how to join.
      </SectionHead>
      <div className="mx-auto mt-14 max-w-[920px] px-5">
        <div data-ticket-wrap className="relative -rotate-[1.5deg] drop-shadow-[0_40px_60px_rgba(0,0,0,.55)]">
          <div className="aspect-[1000/600] w-full sm:aspect-[1000/430] [&>[data-ticket]]:h-full"><InviteTicket /></div>
          <span data-youin className="bubble invisible absolute -right-2 -top-5 rotate-3 border-0 bg-mint font-semibold text-ink opacity-0 md:-right-6"><Face kind="cloud" mood="hype" size={24} />you in?</span>
        </div>
        <p data-link className="mx-auto mt-12 flex w-fit max-w-full items-center gap-3 overflow-hidden rounded-full border border-white/10 bg-ink px-4 py-2.5 font-mono text-[13px] text-mist">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true" className="shrink-0 text-amber"><path d="M10 14a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1 1" /><path d="M14 10a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l1-1" /></svg>
          <span className="truncate">{host}/join/7kq2lma9…?h=Hussam&amp;f=The%20Long%20Ridge</span>
        </p>
      </div>
    </section>
  );
}
