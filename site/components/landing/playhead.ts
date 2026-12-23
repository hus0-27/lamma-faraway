'use client';
import { gsap } from './gsap';

/**
 * Plays a paused timeline the way a person would press play, not the way a finger drags a seek bar.
 *
 * The scroll never sets the time. It only says how far the story should have got: reaching a beat
 * asks for that whole beat, up to its next resting point. The playhead then travels there by
 * itself, and the scroll's pace sets its tempo along a curve that levels off at both ends:
 * a slow scroll still plays each beat at a natural speed, a fast one plays quicker, never a blur.
 * Scrolling back plays it backwards by the same rules.
 *
 * @param rests where the story may stop, in timeline time, ascending. The last one is its end.
 * @param progress the scroll's place in the scene, 0 to 1
 */
export function playhead(tl: gsap.core.Timeline, rests: number[], progress: () => number) {
  const CALM = 0.6, QUICK = 2.6; // tempo, in timeline units a second
  const EDGE = 0.06;             // how far into a beat counts as entering it, so a boundary can't flicker
  const end = rests[rests.length - 1];
  let t = 0, speed = 0, energy = 0, beat = 0, last = -1;

  const tick = (_: number, ms: number) => {
    const dt = Math.min(ms, 50) / 1000;
    if (!dt) return;
    const s = progress() * end;
    if (last < 0) {
      // Arriving part-way down (a reload, a shared link): be there already.
      last = s;
      while (beat < rests.length - 1 && s > rests[beat]) beat++;
      if (s > EDGE) { t = rests[beat]; tl.time(t); }
    }

    // Which beat the scroll is in. `beat` is the resting point it asks for.
    if (s <= EDGE / 2) beat = -1;
    else {
      if (beat < 0) beat = 0;
      while (beat < rests.length - 1 && s > rests[beat] + EDGE) beat++;
      while (beat > 0 && s < rests[beat - 1] - EDGE) beat--;
    }
    const target = beat < 0 ? 0 : rests[beat];

    // The scroll's own pace, remembered for about half a second so the wheel's notches melt together.
    const pace = Math.abs(s - last) / dt;
    last = s;
    energy += (pace - energy) * (1 - Math.exp(-dt / (pace > energy ? 0.12 : 0.5)));

    const gap = target - t;
    if (Math.abs(gap) < 0.002 && Math.abs(speed) < 0.05) {
      speed = 0;
      if (t !== target) { t = target; tl.time(t); }
      return;
    }
    const push = 1 - Math.exp(-(energy / 4 + Math.max(0, Math.abs(gap) - 1) / 3));
    // Scrolled right past the scene: finish up before it leaves the window.
    const hurry = s <= 0 || s >= end ? 1.7 : 1;
    const tempo = (CALM + (QUICK - CALM) * push) * hurry;
    const want = Math.sign(gap) * Math.min(tempo, Math.abs(gap) * 6 + 0.05); // eases to a stop
    speed += (want - speed) * (1 - Math.exp(-dt / 0.14));                    // no sudden changes of pace
    const next = t + speed * dt;
    // Never past the resting point.
    t = (target - next) * gap <= 0 ? target : next;
    tl.time(gsap.utils.clamp(0, end, t));
  };
  gsap.ticker.add(tick);
  return () => gsap.ticker.remove(tick);
}
