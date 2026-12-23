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
import { Splash } from './Splash';
import { useEffect, useState } from 'react';
import { curtain } from './ready';
import { useDownload } from './useDownload';

export function Landing({ release }: { release: PublicRelease | null }) {
  const dl = useDownload(release);
  // The story's faces wait their turn, so the opening's pictures come first.
  const [later, setLater] = useState(true);
  useEffect(() => { curtain.then(() => setLater(false)); }, []);
  return (
    <>
      <Splash />
      <SmoothScroll />
      <Nav href={dl.href} label="Download" />
      <main>
        <Hero href={dl.href} label={dl.label} meta={dl.meta} />
        <div className="story-sheet" data-later={later ? '' : undefined}>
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
