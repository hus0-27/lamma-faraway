'use client';
import { useEffect, useRef, useState } from 'react';
import { Face } from '@/components/Face';
import { DownloadGlyph } from '@/components/landing/Hero';
import { APPLE_ONLY, detectOs, isIntelMac } from '@/components/landing/useDownload';
import { OS_NAMES, OsLogo, type OsName } from '@/components/Os';
import { SendLink } from '@/components/SendLink';
import type { Os } from '@/lib/os';
import type { Kind, PublicRelease } from '@/lib/release';
import { mb, REPO_URL } from '@/lib/site';
import { Wallpapers } from './Wallpapers';

// The sky painting is 1412 × 789; the TV's screen sits here in it.
const W = 1412, SCREEN = { x: 616, y: 148, w: 149, h: 120 };
const ANTENNA = 62, HEADER = 96; // where the antennas start in the painting, and the room the header needs above them
type Chip = 'arm' | 'intel';

const STEPS: Record<OsName, string[]> = {
  mac: ['Open the file and drag Lamma into Applications.', 'Open Lamma.', 'First time only: if macOS stops it, go to System Settings › Privacy & Security › Open Anyway.'],
  windows: ['Run the installer.', 'First time only: if Windows shows “Windows protected your PC”, press More info, then Run anyway.', 'Open Lamma. Allow it on private networks when Windows asks, so friends can reach your room.'],
  android: ['Open the file when it has arrived.', 'First time only: if Android says your browser can’t install unknown apps, press Settings, allow it, and go back.', 'Press Install, then open Lamma. It tells you itself when there is a new version.'],
};

export function Picker({ release, os: guess, soon, error }: { release: PublicRelease | null; os: Os; soon?: string; error: boolean }) {
  const [found, setFound] = useState<Os>(guess);
  const [chip, setChip] = useState<Chip>('arm');
  const [tab, setTab] = useState<OsName>('mac');
  const [tuned, setTuned] = useState(false);   // the TV has landed on your system's channel
  const [going, setGoing] = useState<string | null>(null);
  const [scale, setScale] = useState(1);
  const [drop, setDrop] = useState(0); // on narrow windows the TV hangs lower, clear of the header
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const os = detectOs();
    setFound(os);
    if (os === 'windows' || (os === 'android' && release?.files.android)) setTab(os);
    isIntelMac().then((intel) => { if (intel) setChip('intel'); });
    const t = setTimeout(() => setTuned(true), 900);
    const fit = () => {
      const w = wrap.current?.clientWidth || W, s = Math.max(0.62, Math.min(1.5, w / W));
      setScale(s);
      setDrop(w < 1000 ? Math.max(0, HEADER - ANTENNA * s) : 0);
    };
    fit();
    window.addEventListener('resize', fit);
    return () => { clearTimeout(t); window.removeEventListener('resize', fit); };
  }, []);

  const mine: OsName | null = found === 'mac' || found === 'windows' || found === 'android' ? found : null;
  const macKind: Kind = chip === 'arm' ? 'mac-arm' : 'mac-intel';
  const file = (k: Kind) => release?.files[k];
  const away = found === 'ios' || (found === 'android' && !file('android')); // a phone Lamma doesn't run on yet
  const intelToo = !!file('mac-intel'); // the chip switch appears with the first Intel file
  // Without the list, the release's own page on GitHub; it has nothing for an Intel Mac as far as we know.
  const hrefFor = (k: Kind) => (file(k) ? `/get/${k}` : !release && k !== 'mac-intel' ? `${REPO_URL}/releases/tag/latest` : undefined);

  // The button fills like a download bar, a friend says hi, then the file starts.
  const start = (e: React.MouseEvent<HTMLAnchorElement>, key: string, href: string) => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    e.preventDefault();
    if (going) return;
    setGoing(key);
    setTimeout(() => { window.location.href = href; }, 650);
    setTimeout(() => setGoing(null), 4200);
  };

  const tile = (os: OsName, i: number) => {
    const own = mine === os;
    const kind: Kind | null = os === 'mac' ? macKind : os === 'windows' ? 'windows' : file('android') ? 'android' : null; // Android's button appears with its first release
    const f = kind ? file(kind) : undefined;
    const href = kind ? hrefFor(kind) : undefined;
    const sub = os === 'mac' ? `${chip === 'intel' ? 'Intel' : intelToo ? 'Apple chip' : APPLE_ONLY}${f ? ` · ${mb(f.size)}` : ''}` : os === 'windows' ? `64-bit${f ? ` · ${mb(f.size)}` : ''}` : `phones and tablets${f ? ` · ${mb(f.size)}` : ''}`;
    return (
      <div key={os} className={`rise-in relative flex flex-col items-center rounded-[28px] bg-ink/85 px-6 pb-7 pt-9 text-center backdrop-blur-md ${own ? 'max-sm:order-first shadow-[0_0_0_2px_#FFB547,0_30px_80px_-30px_rgba(255,181,71,.55)]' : 'ring-1 ring-white/10'}`} style={{ ['--i' as string]: 4 + i * 2 }}>
        {own && <span className="absolute -top-3 rounded-full bg-amber px-3 py-1 text-[12px] font-semibold text-ink">this {os === 'android' ? 'phone' : 'computer'}</span>}
        <OsLogo os={os} size={68} className={own ? 'text-cream' : 'text-mist'} />
        <h2 className="mt-5 text-[26px] font-semibold tracking-tight">{OS_NAMES[os]}</h2>
        <p className="tc mt-1.5 min-h-[18px]">{sub}</p>
        {href ? (
          <a href={href} onClick={(e) => start(e, os, href)} className={`press relative mt-6 inline-flex h-[52px] w-full max-w-[220px] items-center justify-center gap-2.5 overflow-hidden rounded-full text-[16px] font-semibold ${own ? 'btn-amber' : 'btn-ghost'}`}>
            <span aria-hidden="true" className={`absolute inset-y-0 left-0 bg-white/35 transition-[width] duration-[650ms] ease-out ${going === os ? 'w-full' : 'w-0'}`} />
            <span className="relative flex items-center gap-2.5"><DownloadGlyph size={22} />{going === os ? 'Starting…' : 'Download'}</span>
          </a>
        ) : (
          <span className="mt-6 inline-flex min-h-[52px] w-full max-w-[220px] items-center justify-center rounded-full bg-white/6 px-4 text-[16px] font-semibold leading-tight text-dim">{os === 'android' ? 'Coming soon' : kind === 'mac-intel' ? APPLE_ONLY : 'Not built yet'}</span>
        )}

        {os === 'windows' && href && <p className="mt-4 max-w-[230px] text-[13.5px] leading-snug text-dim">Windows hasn’t met Lamma yet. Press More info, then Run anyway.</p>}
        {os === 'mac' && intelToo && (
          <div role="radiogroup" aria-label="Which Mac" className="mt-4 inline-flex rounded-full bg-white/6 p-1">
            {(['arm', 'intel'] as Chip[]).map((c) => (
              <button key={c} type="button" role="radio" aria-checked={chip === c} onClick={() => setChip(c)} className={`press min-h-[44px] rounded-full px-3.5 text-[13px] font-medium ${chip === c ? 'bg-cream text-ink' : 'text-mist hover:text-cream'}`}>{c === 'arm' ? 'Apple chip' : 'Intel'}</button>
            ))}
          </div>
        )}
        {going === os && (
          <p className="bubble bubble-cream absolute -bottom-6 left-1/2 z-10 -translate-x-1/2 animate-[rise_300ms_cubic-bezier(.23,1,.32,1)]"><Face kind="llama" mood="hype" size={36} />see you inside</p>
        )}
      </div>
    );
  };

  const rows: { os: OsName; name: string; kind: Kind }[] = [
    { os: 'mac', name: 'macOS · Apple chip', kind: 'mac-arm' },
    ...(intelToo ? [{ os: 'mac' as const, name: 'macOS · Intel', kind: 'mac-intel' as const }] : []),
    { os: 'windows', name: 'Windows 10 and 11', kind: 'windows' },
    { os: 'windows', name: 'Windows · no install (zip)', kind: 'windows-zip' },
    ...(file('android') ? [{ os: 'android' as const, name: 'Android', kind: 'android' as const }] : []),
  ];

  return (
    <main className="-mt-20">
      {/* The sky, with the TV tuned to your system. */}
      <div ref={wrap} className="relative overflow-hidden" style={{ height: 470 * Math.max(scale, 0.8) + drop }}>
        <div className="absolute left-1/2 origin-top" style={{ top: drop, width: W, height: 789, transform: `translateX(-50%) scale(${scale})` }}>
          <img src="/b/7f90450dfd16a3995bf64597e056cdc0.webp" alt="" className="absolute inset-0 h-full w-full select-none" draggable={false} />
          <div className="absolute flex items-center justify-center overflow-hidden rounded-[14px] bg-[#141a3a]" style={{ left: SCREEN.x - 2, top: SCREEN.y - 2, width: SCREEN.w + 4, height: SCREEN.h + 4 }}>
            <span className="tv-static absolute -inset-5" style={{ opacity: tuned ? 0 : 0.95 }} />
            <span className={`relative text-cream transition-[opacity,transform] duration-300 ease-out ${tuned ? 'scale-100 opacity-100' : 'scale-75 opacity-0'}`}>
              {mine ? <OsLogo os={mine} size={64} /> : <DownloadGlyph size={56} />}
            </span>
          </div>
        </div>
        {drop > 0 && <div className="pointer-events-none absolute inset-x-0 h-8 bg-gradient-to-b from-night to-transparent" style={{ top: drop - 1 }} />}
        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[55%] bg-gradient-to-t from-night via-night/70 to-transparent" />
        <div className="absolute inset-x-0 bottom-6 text-center">
          <h1 className="rise-in text-[clamp(48px,7vw,88px)] font-semibold leading-[.95] tracking-[-0.045em]" style={{ ['--i' as string]: 1 }}>Get Lamma</h1>
          <p className="rise-in mt-3 text-[18px] text-mist" style={{ ['--i' as string]: 2 }}>Free. No account.</p>
        </div>
      </div>

      <div className="col">
        {(soon || error) && (
          <p className="mb-6 mt-4 rounded-2xl border border-amber/30 bg-amber/10 px-5 py-4 text-[15px]">
            {error
              ? <>The download list is out of reach for a moment. Try again shortly, or use <a href={`${REPO_URL}/releases`} className="font-semibold text-amber underline underline-offset-4">the releases page on GitHub</a>.</>
              : 'That download isn’t built yet. Here’s everything that is.'}
          </p>
        )}
        {away && (
          <div className="mx-auto mb-12 mt-4 flex max-w-[340px] flex-col items-center gap-5 text-center">
            <p className="text-[17px] leading-snug text-mist">Lamma runs on Mac and Windows.{found === 'android' && <><br />Android is on the way.</>}</p>
            <SendLink phone path="/download" label="Send this to my computer" />
          </div>
        )}
        <div className="mx-auto mt-6 grid max-w-[980px] gap-5 sm:grid-cols-3">{(['mac', 'windows', 'android'] as OsName[]).map(tile)}</div>
        <p className="tc mt-6 text-center">{[release?.version, `macOS ${release?.macMin ?? '15'} or later`, 'Windows 10 and 11'].filter(Boolean).join(' · ')}</p>

        <section className="mx-auto mt-24 max-w-[980px]">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <h2 className="text-[28px] font-semibold tracking-tight">Opening it the first time</h2>
            <div role="tablist" aria-label="System" className="inline-flex rounded-full bg-ink p-1 ring-1 ring-white/8">
              {(['mac', 'windows', ...(file('android') ? ['android'] : [])] as OsName[]).map((t) => (
                <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={`press inline-flex min-h-[44px] items-center gap-2 rounded-full px-4 text-[14px] font-medium ${tab === t ? 'bg-cream text-ink' : 'text-mist hover:text-cream'}`}><OsLogo os={t} size={20} />{OS_NAMES[t]}</button>
              ))}
            </div>
          </div>
          <ol key={tab} className="mt-6 grid gap-4 md:grid-cols-3">
            {STEPS[tab].map((s, i) => (
              <li key={i} className="rise-in rounded-[22px] bg-ink p-6 ring-1 ring-white/8" style={{ ['--i' as string]: i }}>
                <span className="text-[40px] font-semibold leading-none text-amber">{i + 1}</span>
                <p className="mt-4 text-[15.5px] leading-relaxed text-mist">{s}</p>
              </li>
            ))}
          </ol>
          <p className="mt-5 max-w-[80ch] text-[13.5px] leading-relaxed text-dim">The extra step is there because Lamma is a small free project that isn’t signed by Apple or Microsoft yet, or in Google’s store. Nothing is wrong with your {tab === 'android' ? 'phone' : 'computer'}.</p>
        </section>

        <section id="all" className="mx-auto mt-20 max-w-[980px]">
          <h2 className="text-[28px] font-semibold tracking-tight">Every file</h2>
          <ul className="mt-5 divide-y divide-white/8 border-y border-white/8">
            {rows.map((r) => {
              const f = file(r.kind), href = hrefFor(r.kind);
              return (
                <li key={r.kind} className="flex flex-wrap items-center gap-x-5 gap-y-1 py-4">
                  <OsLogo os={r.os} size={24} className="text-mist" />
                  <span className="min-w-[210px] text-[16px] font-semibold">{r.name}{f ? <span className="ml-2 font-normal text-dim">{mb(f.size)}</span> : null}</span>
                  <span className="min-w-0 flex-1 truncate font-mono text-[12px] text-dim" title={f?.sha256 || undefined}>{f?.sha256 ? `SHA-256 ${f.sha256}` : f ? '' : release ? 'not built yet' : ''}</span>
                  {href ? <a href={href} className="inline-flex min-h-[44px] items-center text-[15px] font-semibold">Download</a> : <span className="inline-flex min-h-[44px] items-center text-[15px] text-dim">Soon</span>}
                </li>
              );
            })}
            <li className="flex flex-wrap items-center gap-x-5 gap-y-1 py-4">
              <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="text-mist"><path d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14" /></svg>
              <span className="min-w-[210px] text-[16px] font-semibold">Linux and everything else</span>
              <span className="min-w-0 flex-1 text-[14px] text-dim">Build it from the source code with Rust and mpv.</span>
              <a href={REPO_URL} className="inline-flex min-h-[44px] items-center text-[15px] font-semibold">Source code</a>
            </li>
          </ul>
          <p className="tc mt-5">{release?.version ? `Version ${release.version} · ` : ''}<a href={`${REPO_URL}/releases`} className="inline-flex min-h-[44px] items-center underline underline-offset-4">all releases</a></p>
        </section>

        <Wallpapers />
      </div>
    </main>
  );
}
