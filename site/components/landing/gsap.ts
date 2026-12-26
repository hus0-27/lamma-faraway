'use client';
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { SplitText } from 'gsap/SplitText';
import { DrawSVGPlugin } from 'gsap/DrawSVGPlugin';
import { MotionPathPlugin } from 'gsap/MotionPathPlugin';
import { Flip } from 'gsap/Flip';
import { useGSAP } from '@gsap/react';

if (typeof window !== 'undefined') {
  gsap.registerPlugin(ScrollTrigger, SplitText, DrawSVGPlugin, MotionPathPlugin, Flip, useGSAP);
  // Emil's curves: quick out for things arriving, smooth in-out for things moving on screen.
  gsap.defaults({ ease: 'expo.out', duration: 0.7 });
}

/** The conditions every scene is written for. */
export const MQ = {
  motion: '(prefers-reduced-motion: no-preference)',
  still: '(prefers-reduced-motion: reduce)',
  wide: '(min-width: 768px)', tall: '(min-width: 768px) and (orientation: portrait)',
};

export { gsap, ScrollTrigger, SplitText, Flip, useGSAP };
