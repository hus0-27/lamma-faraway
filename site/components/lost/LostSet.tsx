'use client';
import { useEffect, useRef, useState } from 'react';

// Lamma's television, off the air. Built from CSS 3D: a stack of rounded slices makes the body, so its corners stay round
// from any side. It leans after the pointer, its knob changes the channel, and somebody is hiding behind it.

const DEPTH = 42;
// 5 × 7 pixel digits. The nought holds a play button.
const FOUR = ['#..#.', '#..#.', '#..#.', '#####', '...#.', '...#.', '...#.'];
const NOUGHT = ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'];
const Glyph = ({ rows, x }: { rows: string[]; x: number }) => (
  <g transform={`translate(${x} 336)`}>{rows.flatMap((r, y) => [...r].map((c, i) => (c === '#' ? <rect key={`${y}-${i}`} x={i * 15} y={y * 15} width="15.4" height="15.4" /> : null)))}</g>
);
// The six colours a friend can pick in Lamma, as bars that bend with the glass.
const BARS = ['#F2604F', '#FF9A3D', '#FFD057', '#5FD39A', '#5B8DFF', '#FF8CC3', '#16131C'];
const edge = (i: number) => { const x = (660 / 7) * i, b = (x - 330) * 0.1; return { x, b }; };
const bar = (i: number) => { const a = edge(i), z = edge(i + 1); return `M${a.x} 0Q${a.x + a.b * 2} 230 ${a.x} 460L${z.x + 1} 460Q${z.x + 1 + z.b * 2} 230 ${z.x + 1} 0Z`; };

const CHANNELS = [null, 'p-moon', 'p-bike', 'p-robot', 'p-ghosts'] as const;
// The antennas, one pixel at a time. The right one has given up.
const LEFT = [[0, 0], [-1, -1], [-2, -2], [-3, -3], [-4, -4]], RIGHT = [[1.6, 0], [2.6, -1], [3.6, -2], [4.6, -1.4], [5.4, -0.4]];

export function LostSet() {
  const root = useRef<HTMLDivElement>(null);
  const [turn, setTurn] = useState(0);
  const [snow, setSnow] = useState(true);
  const channel = CHANNELS[turn % CHANNELS.length];

  // Every change of channel passes through snow, the first picture too.
  useEffect(() => { setSnow(true); const t = setTimeout(() => setSnow(false), turn ? 420 : 700); return () => clearTimeout(t); }, [turn]);

  useEffect(() => {
    if (!window.matchMedia('(hover: hover) and (prefers-reduced-motion: no-preference)').matches) return;
    let x = 0, y = 0, tx = 0, ty = 0, raf = 0;
    const step = () => {
      x += (tx - x) * 0.07; y += (ty - y) * 0.07;
      root.current?.style.setProperty('--lean-x', x.toFixed(3));
      root.current?.style.setProperty('--lean-y', y.toFixed(3));
      raf = Math.abs(tx - x) + Math.abs(ty - y) > 0.002 ? requestAnimationFrame(step) : 0;
    };
    const move = (e: PointerEvent) => { tx = (e.clientX / innerWidth) * 2 - 1; ty = (e.clientY / innerHeight) * 2 - 1; if (!raf) raf = requestAnimationFrame(step); };
    window.addEventListener('pointermove', move, { passive: true });
    return () => { window.removeEventListener('pointermove', move); cancelAnimationFrame(raf); };
  }, []);

  const next = () => setTurn((t) => t + 1);
  return (
    <div ref={root} className="set-stage">
      <div className="set-shadow" aria-hidden="true" />
      <div className="set">
        <div className="set-friend" key={turn} aria-hidden="true"><img src={`/art/lost-${channel ? 'happy' : 'shook'}.webp`} alt="" draggable={false} /></div>
        {Array.from({ length: DEPTH }, (_, i) => <i key={i} className="set-slice" style={{ ['--z' as string]: DEPTH - i }} aria-hidden="true" />)}
        <div className="set-vents" aria-hidden="true"><i /><i /><i /><i /></div>
        <div className="set-antennas" aria-hidden="true">
          <b />
          {[LEFT, RIGHT].map((side, s) => side.map(([x, y], i) => <i key={`${s}${i}`} data-tip={i === side.length - 1 ? '' : undefined} style={{ ['--x' as string]: x, ['--y' as string]: y }} />))}
        </div>
        <div className="set-face">
          <button type="button" className="set-screen" onClick={next} tabIndex={-1} aria-hidden="true">
            {channel ? <img src={`/art/${channel}.webp`} alt="" draggable={false} /> : (
              <svg viewBox="0 0 660 580" preserveAspectRatio="none">
                {BARS.map((c, i) => <path key={c} d={bar(i)} fill={c} />)}
                <rect y="460" width="660" height="120" fill="#0E0D12" />
                {Array.from({ length: 8 }, (_, i) => <rect key={i} x={(660 / 8) * i} y="478" width={660 / 8 + 0.5} height="102" fill={`hsl(38 ${20 - i}% ${8 + i * 12}%)`} />)}
                <rect x="112" y="304" width="436" height="169" fill="#0E0D12" />
                <g fill="#F2EBDD"><Glyph rows={FOUR} x={156} /><Glyph rows={NOUGHT} x={292} /><Glyph rows={FOUR} x={429} /></g>
                <path d="M322 370l25 18.500-25 18.500z" fill="#FFB547" />
              </svg>
            )}
            <span className="tv-static set-snow" style={{ opacity: snow ? 1 : 0 }} />
            <span className="set-lines" /><span className="set-glass" />
          </button>
          <div className="set-panel">
            <button type="button" className="set-knob" onClick={next} aria-label="Change the channel"><span style={{ transform: `rotate(${-30 + turn * 45}deg)` }} /></button>
            <span className="set-knob set-knob-2" aria-hidden="true"><span /></span>
            <span className="set-grille" aria-hidden="true"><i /><i /><i /><i /></span>
          </div>
        </div>
      </div>
    </div>
  );
}
