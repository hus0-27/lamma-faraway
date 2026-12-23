'use client';
import type { PublicRelease } from '@/lib/release';
import { HesokenStrip } from '../hesoken/HesokenStrip';
import { Devices } from './Devices';
import { Evening } from './Evening';
import { Hero } from './Hero';
import { Invite } from './Invite';
import { Moments } from './Moments';
import { Nav } from './Nav';
import { Pick } from './Pick';
import { Footer, Seat } from './Seat';
import { Send } from './Send';
import { SmoothScroll } from './SmoothScroll';
import { Spine } from './Spine';
import { useDownload } from './useDownload';

export function Landing({ release }: { release: PublicRelease | null }) {
  const dl = useDownload(release);
  return (
    <>
      <SmoothScroll />
      <Nav href={dl.href} label="Download" />
      <main>
        <Hero href={dl.href} label={dl.label} meta={dl.meta} />
        <div className="story-sheet">
          <Spine />
          <Pick />
          <Send />
          <Devices />
          <Evening />
          <Moments />
          <Invite />
          <Seat href={dl.href} label={dl.label} meta={dl.meta} />
        </div>
        <Footer />
      </main>
      <HesokenStrip />
    </>
  );
}
