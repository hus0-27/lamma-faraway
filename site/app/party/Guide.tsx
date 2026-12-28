'use client';
import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import { Face } from '@/components/Face';
import { Crown } from '@/components/InviteTicket';
import { gsap, MQ, useGSAP } from '@/components/landing/gsap';
import { DownloadGlyph } from '@/components/landing/Hero';
import { detectOs } from '@/components/landing/useDownload';
import { OS_NAMES, OsLogo, type OsName } from '@/components/Os';
import { CAST, type Kind, type Mood } from '@/lib/faces';

const STILL = '/art/still.webp';
const PICKER: Kind[] = ['llama', 'bear', 'cloud', 'penguin', 'owl', 'ghost', 'sun', 'wolf', 'sheep', 'popcorn', 'tv', 'moon'];
const COLOURS = ['#FF7A93', '#FFB547', '#FFE07A', '#5FE0B0', '#7CC4FF', '#B9A2FF'];
const BURSTS: Mood[] = ['lol', 'adore', 'shook', 'hype'];

/** A small screen playing the film, with whatever sits on top of it. */
function Film({ className = '', children }: { className?: string; children?: React.ReactNode }) {
  return (
    <div className={`relative overflow-hidden bg-black ${className}`}>
      <img src={STILL} alt="" className="absolute inset-0 h-full w-full object-cover" loading="lazy" />
      {children}
    </div>
  );
}
const Bar = ({ time = '0:41:12' }: { time?: string }) => (
  <div className="absolute inset-x-2 bottom-2 flex items-center gap-2">
    <span className="h-[3px] flex-1 overflow-hidden rounded-full bg-white/25"><span className="block h-full w-[37%] rounded-full bg-amber" /></span>
    <span className="rounded bg-black/55 px-1.5 py-0.5 font-mono text-[10px] text-cream">{time}</span>
  </div>
);
const Line = ({ who, text, small }: { who: keyof typeof CAST; text: string; small?: boolean }) => (
  <p className={`flex items-center gap-1.5 rounded-full bg-ink/85 pr-2.5 text-cream ${small ? 'text-[9px]' : 'text-[11px]'}`}>
    <Face kind={CAST[who].kind} size={small ? 16 : 22} /><b style={{ color: CAST[who].ink }}>{CAST[who].name}</b>{text}
  </p>
);
const Step = ({ n, title, children, chips }: { n: string; title: string; children: React.ReactNode; chips: React.ReactNode }) => (
  <div>
    <span className="flex h-11 w-11 items-center justify-center rounded-full bg-ink font-mono text-[14px] font-medium text-amber">{n}</span>
    <h3 className="mt-5 text-[clamp(28px,3vw,40px)] font-semibold leading-[1.05] tracking-[-0.03em]">{title}</h3>
    <p className="mt-3 max-w-[40ch] text-[17px] leading-[1.55] text-[#4A4553]">{children}</p>
    <div className="mt-5 flex flex-wrap items-center gap-2">{chips}</div>
  </div>
);
const Then = () => <span aria-hidden="true" className="text-[#9A8F80]">›</span>;

/** `android`: the release has an Android file. Until then everything Android here says "soon". */
export function Guide({ android }: { android: boolean }) {
  const root = useRef<HTMLElement>(null);
  const [os, setOs] = useState<OsName>('mac');
  const [tick, setTick] = useState(0);

  useEffect(() => {
    const found = detectOs();
    if (found === 'windows' || found === 'android') setOs(found);
    if (window.matchMedia(MQ.still).matches) return;
    // One slow clock drives the page's little loops: the face picker, the countdown, the reactions.
    const id = setInterval(() => { if (!document.hidden) setTick((t) => t + 1); }, 900);
    return () => clearInterval(id);
  }, []);

  useGSAP(() => {
    const mm = gsap.matchMedia();
    mm.add(MQ.motion, () => {
      gsap.from('[data-device]', { y: 50, autoAlpha: 0, scale: 0.94, duration: 1, stagger: 0.12, ease: 'expo.out', delay: 0.25 });
      gsap.utils.toArray<HTMLElement>('[data-reveal]').forEach((el) => {
        gsap.from(el.children, { y: 36, autoAlpha: 0, duration: 0.8, stagger: 0.1, ease: 'expo.out', scrollTrigger: { trigger: el, start: 'top 82%', once: true } });
      });
    });
  }, { scope: root });

  const desktop = os !== 'android';
  const ready = desktop || android;
  const paste = os === 'mac' ? <><span className="kbd">⌘</span><span className="kbd">V</span></> : os === 'windows' ? <><span className="kbd">Ctrl</span><span className="kbd">V</span></> : <span className="kbd">Share</span>;
  const picked = PICKER[tick % PICKER.length];
  const count = ['3', '2', '1', '▶'][tick % 4];
  const burst = BURSTS[Math.floor(tick / 4) % BURSTS.length];
  const lit = (d: OsName) => (os === d ? 'shadow-[0_0_0_2px_#FFB547,0_30px_80px_-30px_rgba(255,181,71,.6)]' : 'ring-1 ring-white/12');
  const You = ({ d }: { d: OsName }) => os === d ? <span className="absolute -top-3 left-4 z-10 rounded-full bg-amber px-2.5 py-0.5 text-[12px] font-semibold text-ink">you</span> : null;
  // One reaction, on every screen at the same moment.
  const Burst = ({ size }: { size: number }) => <span key={burst + Math.floor(tick / 4)} className="pop-react absolute left-1/2 top-1/2" style={{ marginLeft: -size / 2, marginTop: -size / 2 }}><Face kind="cat" mood={burst} size={size} /></span>;

  return (
    <main ref={root}>
      {/* Opening: one room, three kinds of screen. */}
      <section className="col pb-20 pt-6 text-center md:pt-10">
        <p className="rise-in eyebrow text-mist">mac · windows · android</p>
        <h1 className="rise-in mt-5 text-[clamp(44px,7.4vw,104px)] font-semibold leading-[.95] tracking-[-0.045em]" style={{ ['--i' as string]: 1 }}>Cross-platform party</h1>
        <p className="rise-in mt-4 text-[clamp(17px,1.6vw,21px)] text-mist" style={{ ['--i' as string]: 2 }}>One room. Everyone on their own screen, on the same second.</p>

        <div className="rise-in mt-8 inline-flex flex-wrap items-center justify-center gap-3" style={{ ['--i' as string]: 3 }}>
          <span className="text-[15px] text-dim">I’m on</span>
          <div role="radiogroup" aria-label="Your device" className="inline-flex rounded-full bg-ink p-1 ring-1 ring-white/10">
            {(['mac', 'windows', 'android'] as OsName[]).map((d) => (
              <button key={d} type="button" role="radio" aria-checked={os === d} onClick={() => setOs(d)} className={`press inline-flex min-h-[44px] items-center gap-2 rounded-full px-4 max-[400px]:gap-1.5 max-[400px]:px-3 max-[350px]:[&>svg]:hidden text-[15px] font-medium ${os === d ? 'bg-cream text-ink' : 'text-mist hover:text-cream'}`}>
                <OsLogo os={d} size={20} />{d === 'mac' ? 'Mac' : OS_NAMES[d]}
              </button>
            ))}
          </div>
        </div>

        <div className="relative mx-auto mt-12 h-[300px] w-full max-w-[1000px] sm:h-[400px]">
          <svg viewBox="0 0 1000 400" preserveAspectRatio="none" className="absolute inset-0 h-full w-full" aria-hidden="true">
            {['M500 46 C 330 60, 210 90, 190 150', 'M500 46 C 500 70, 520 80, 540 96', 'M500 46 C 700 56, 850 100, 868 170'].map((d, i) => (
              <g key={i}>
                <path d={d} fill="none" stroke="#FFB547" strokeOpacity=".7" strokeWidth="2" strokeLinecap="round" className="flow-line" vectorEffect="non-scaling-stroke" />
                <circle r="5" fill="#FFE2A0"><animateMotion dur={`${2.2 + i * 0.4}s`} repeatCount="indefinite" path={d} /></circle>
              </g>
            ))}
          </svg>
          <p className="code-pulse absolute left-1/2 top-[6%] z-20 inline-flex -translate-x-1/2 items-center gap-2.5 whitespace-nowrap rounded-full bg-cream py-1.5 pl-4 pr-1.5 text-[14px] font-semibold text-ink">
            Friday film night <span className="rounded-full bg-ink px-3 py-1.5 font-mono text-[13px] font-medium tracking-[0.06em] text-cream">7KQ2-LMA9</span>
          </p>
          {/* Windows PC, at the back */}
          <div data-device className="absolute left-[36%] top-[22%] w-[40%]">
            <div className={`relative rounded-[12px] bg-[#1F1C26] p-[2.5%] ${lit('windows')}`}><You d="windows" /><Film className="aspect-[16/9.4] w-full rounded-[5px]"><Bar /></Film></div>
            <div className="mx-auto h-[26px] w-[12%] bg-[#2A2632]" /><div className="mx-auto h-[7px] w-[34%] rounded-full bg-[#2A2632]" />
            <span className="absolute -top-5 right-[10%]"><Face kind="cat" mood="laugh" size={44} label="Yacine" /></span>
          </div>
          {/* Mac, in front */}
          <div data-device className="absolute left-[2%] top-[36%] z-10 w-[40%]">
            <div className={`relative rounded-t-[14px] bg-[#2B2833] p-[2.5%] ${lit('mac')}`}><You d="mac" /><Film className="aspect-[16/10] w-full rounded-[5px]"><Bar /></Film></div>
            <div className="-mx-[6%] h-[10px] rounded-b-[12px] bg-gradient-to-b from-[#3A3644] to-[#24212B]" />
            <span className="absolute -top-6 left-[8%]"><Crown size={20} /><Face kind="llama" mood="happy" size={44} label="Hussam, the host" /></span>
          </div>
          {/* Android phone */}
          <div data-device className="absolute right-[3%] top-[40%] z-20 w-[17%] min-w-[78px]">
            <div className={`relative rounded-[18px] bg-[#1F1C26] p-[5%] ${lit('android')}`}><You d="android" />
              <div className="flex aspect-[9/17] flex-col justify-center gap-1.5 overflow-hidden rounded-[13px] bg-black"><Film className="aspect-video w-full" /><div className="hidden flex-col items-start gap-1 px-1.5 sm:flex"><Line who="yacine" text="NO WAY" small /><Line who="rania" text="again!" small /></div></div>
            </div>
            <span className="absolute -top-6 left-1/2 -ml-[22px]"><Face kind="cloud" mood="adore" size={44} label="Rania" /></span>
          </div>
        </div>
      </section>

      {/* Six steps, on paper. */}
      <section className="rounded-t-[clamp(28px,5vw,64px)] bg-cream py-[clamp(64px,9vw,120px)] text-ink">
        <div className="col">
          <p className="chip">the party in six moves</p>
          <h2 className="mt-5 max-w-[16ch] text-[clamp(34px,4.6vw,60px)] font-semibold leading-[1.02] tracking-[-0.035em]">From nothing to the opening scene</h2>

          <div className="mt-16 space-y-[clamp(56px,8vw,110px)]">
            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="flex flex-col items-center gap-5 rounded-[28px] bg-ink p-5 text-cream sm:p-8">
                <div className="grid w-full max-w-[300px] grid-cols-3 gap-3">
                  {(['mac', 'windows', 'android'] as OsName[]).map((d) => (
                    <span key={d} className={`flex h-[104px] flex-col items-center justify-center gap-2 rounded-[18px] transition-colors duration-200 ${os === d ? 'bg-amber/15 text-amber shadow-[0_0_0_2px_#FFB547]' : 'bg-white/5 text-mist'}`}>
                      <OsLogo os={d} size={40} /><span className="text-[13px] font-semibold">{d === 'mac' ? 'macOS' : OS_NAMES[d]}</span><span className="font-mono text-[10px] opacity-70">{d === 'android' && !android ? 'soon' : 'free'}</span>
                    </span>
                  ))}
                </div>
              </div>
              <Step n="01" title="Get Lamma" chips={desktop
                ? <>{os === 'mac' ? <><span className="chip">Open the download</span><Then /><span className="chip">Drag Lamma to Applications</span></> : <><span className="chip">Run the installer</span><Then /><span className="chip">More info › Run anyway</span></>}</>
                : ready ? <><span className="chip">Open the download</span><Then /><span className="chip">Install</span></>
                : <span className="chip">Coming soon to Android</span>}>
                On every computer in the party. Free, no account.{' '}
                {ready
                  ? <Link href="/download" className="press mt-4 flex h-12 w-fit items-center gap-2.5 rounded-full bg-ink px-5 text-[15px] font-semibold !text-cream"><DownloadGlyph />Download for {OS_NAMES[os]}</Link>
                  : <span className="mt-2 block text-[15px]">Android is on the way; Mac and Windows are ready now.</span>}
              </Step>
            </div>

            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="md:order-2">
                <div className="flex items-center gap-6 rounded-[28px] bg-ink p-7 text-cream">
                  <div className="grid grid-cols-4 gap-2">
                    {PICKER.map((k) => <span key={k} className={`rounded-xl p-1 transition-[box-shadow,background-color] duration-200 ${k === picked ? 'bg-amber/15 shadow-[0_0_0_2px_#FFB547]' : ''}`}><Face kind={k} size={40} /></span>)}
                  </div>
                  <div className="flex flex-1 flex-col items-center gap-4">
                    <span className="flex h-[104px] w-[104px] items-center justify-center rounded-full transition-colors duration-300" style={{ background: COLOURS[tick % COLOURS.length] }}><Face kind={picked} mood="happy" size={84} /></span>
                    <span className="flex gap-1.5">{COLOURS.map((c, i) => <i key={c} className={`h-4 w-4 rounded-full ${i === tick % COLOURS.length ? 'ring-2 ring-cream ring-offset-2 ring-offset-ink' : ''}`} style={{ background: c }} />)}</span>
                  </div>
                </div>
              </div>
              <Step n="02" title="Be someone" chips={<><span className="chip">{desktop ? 'Click' : 'Tap'} a face</span><span className="chip">{desktop ? 'Click' : 'Tap'} a colour</span></>}>
                A character and a colour. Nobody else in the room can wear yours.
              </Step>
            </div>

            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="flex items-center gap-6 rounded-[28px] bg-ink p-7 text-cream">
                <img src="/art/p-poster.webp" alt="Poster for The Long Ridge" className="w-[34%] -rotate-3 rounded-[12px] shadow-[0_18px_40px_-14px_rgba(0,0,0,.7)]" loading="lazy" />
                <div>
                  <p className="text-[22px] font-semibold tracking-tight">The Long Ridge</p>
                  <p className="tc mt-1">1 h 52 · MKV · lobby</p>
                  <div className="mt-5 flex items-end gap-3">
                    <span className="relative flex flex-col items-center gap-1"><Crown size={20} /><Face kind="llama" size={48} /><span className="text-[11px] text-mist">Hussam</span></span>
                    {[0, 1].map((i) => <span key={i} className="flex flex-col items-center gap-1"><span className="flex h-12 w-12 items-center justify-center rounded-full border-2 border-dashed border-white/25 text-[20px] text-mist">+</span><span className="text-[11px] text-dim">free</span></span>)}
                  </div>
                  <p className="mt-4 flex items-center gap-2 text-[12.5px] text-mist"><i className="h-2 w-2 rounded-full bg-amber" />starts once two are in</p>
                </div>
              </div>
              <Step n="03" title="Open a film" chips={<><span className="chip">Library</span><Then /><span className="chip">{desktop ? 'Click' : 'Tap'} a film</span><Then /><span className="chip">Lobby</span></>}>
                Any film opens in a lobby. You made the room, so you wear the crown. Watching starts once two or more people are in.
              </Step>
            </div>

            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="md:order-2">
                <div className="relative flex min-h-[250px] flex-col justify-end gap-2 overflow-hidden rounded-[28px] bg-[#E3D8C4] p-6">
                  <p className="w-fit rounded-2xl rounded-bl-md bg-white px-4 py-2 text-[14px] shadow-sm">film tonight?</p>
                  <div className="fly-in ml-auto w-[62%] overflow-hidden rounded-2xl rounded-br-md bg-white shadow-[0_0_0_2px_#5FE0B0,0_14px_30px_-14px_rgba(0,0,0,.4)]">
                    <img src={STILL} alt="" className="aspect-[16/7] w-full object-cover" loading="lazy" />
                    <p className="px-3 pt-2 text-[13.5px] font-semibold leading-tight">Hussam invites you to watch The Long Ridge</p>
                    <p className="px-3 pb-2.5 text-[11.5px] text-[#6A6375]">Lamma · 7KQ2-LMA9</p>
                  </div>
                  <p className="flex w-fit items-center gap-2 rounded-2xl rounded-bl-md bg-white px-3 py-1.5 text-[14px] shadow-sm">in <Face kind="cat" mood="hype" size={26} /></p>
                </div>
              </div>
              <Step n="04" title="Send the link" chips={<><span className="chip">Invite</span><Then /><span className="chip">Copy invite</span><Then /><span className="chip gap-1.5">{paste} anywhere</span></>}>
                Drop it in any chat. Your friend opens it, gets Lamma if they need it, and joins. Or read out the code.
              </Step>
            </div>

            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="flex items-center justify-between gap-6 rounded-[28px] bg-ink p-8 text-cream">
                <div className="grid grid-cols-2 gap-x-5 gap-y-4">
                  {(['hussam', 'yacine', 'rania', 'amine'] as const).map((w, i) => (
                    <span key={w} className="relative flex flex-col items-center gap-1">
                      {i === 0 && <Crown size={20} />}
                      <Face kind={CAST[w].kind} mood={count === '▶' ? 'hype' : 'happy'} size={52} />
                      <i className="absolute bottom-5 right-0 flex h-5 w-5 items-center justify-center rounded-full bg-mint text-ink ring-2 ring-ink"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3.5" strokeLinecap="round" strokeLinejoin="round"><path d="m5 12.5 4.5 4.5L19 7" /></svg></i>
                      <span className="text-[11px] text-mist">{CAST[w].name}</span>
                    </span>
                  ))}
                </div>
                <span key={count} className="flex h-[128px] w-[128px] animate-[rise_300ms_cubic-bezier(.23,1,.32,1)] items-center justify-center rounded-full text-[64px] font-semibold text-amber shadow-[inset_0_0_0_3px_#FFB547,0_0_50px_rgba(255,181,71,.3)]">{count}</span>
              </div>
              <Step n="05" title="Ready, 3·2·1" chips={<><span className="chip">Pick subtitles</span><Then /><span className="chip">{desktop ? 'Click' : 'Tap'} your seat</span></>}>
                Subtitles are picked once, for everyone. Take your seat; Lamma counts the room in.
              </Step>
            </div>

            <div data-reveal className="grid items-center gap-10 md:grid-cols-2">
              <div className="md:order-2">
                <div className="flex gap-2 rounded-[28px] bg-ink p-4">
                  <Film className="aspect-[16/10] flex-1 rounded-[16px]"><Burst size={54} /><Bar /></Film>
                  <div className="hidden w-[36%] flex-col justify-end gap-1.5 sm:flex"><Line who="yacine" text="that llama" /><Line who="rania" text="same ridge?" /><Line who="hussam" text="watch left" /><span className="mt-1 rounded-full bg-white/8 px-3 py-2 text-[11px] text-dim">Message</span></div>
                </div>
              </div>
              <Step n="06" title="Watch and talk" chips={desktop
                ? <><span className="chip gap-1.5"><span className="kbd">Enter</span>type</span><span className="chip gap-1.5"><span className="kbd">Esc</span>hide chat</span><span className="chip">Sync</span><span className="chip">Reactions: click fast to spam</span></>
                : <><span className="chip">Tap: controls</span><span className="chip">Hold: reactions</span><span className="chip">Swipe up: chat</span><span className="chip">Double-tap a side: 10 s</span></>}>
                Pause, skip and jump together. Chat and reactions reach every screen.
              </Step>
            </div>
          </div>
        </div>
      </section>

      {/* Same moment, everywhere. */}
      <section className="col py-[clamp(72px,10vw,130px)]">
        <p className="eyebrow">0:41:12, three screens</p>
        <h2 className="mt-4 text-[clamp(34px,4.6vw,60px)] font-semibold leading-[1.02] tracking-[-0.035em]">Same moment, everywhere</h2>
        <p className="mt-4 max-w-[46ch] text-[18px] leading-relaxed text-mist">Yacine laughs on his PC. Everyone sees it, wherever they are.</p>
        <div data-reveal className="mt-12 grid items-end gap-6 md:grid-cols-[1.25fr_1.1fr_.5fr_.7fr]">
          <figure>
            <div className={`flex gap-1.5 rounded-[14px] bg-[#2B2833] p-2 ${lit('mac')}`}><Film className="aspect-[16/11] flex-1 rounded-[6px]"><Burst size={42} /><Bar /></Film><div className="flex w-[34%] flex-col justify-end gap-1"><Line who="yacine" text="I can’t" small /><Line who="rania" text="again!" small /></div></div>
            <figcaption className="mt-3 flex items-center gap-2 text-[14px] text-mist"><OsLogo os="mac" size={20} /><b className="text-cream">Mac</b> chat beside the film</figcaption>
          </figure>
          <figure>
            <div className={`rounded-[12px] bg-[#1F1C26] p-2 ${lit('windows')}`}><Film className="aspect-[16/10] w-full rounded-[5px]"><Burst size={42} /><div className="absolute right-2 top-2 flex flex-col items-end gap-1"><Line who="yacine" text="I can’t" small /><Line who="rania" text="again!" small /></div><Bar /></Film></div>
            <figcaption className="mt-3 flex items-center gap-2 text-[14px] text-mist"><OsLogo os="windows" size={20} /><b className="text-cream">Windows</b> chat floats over the film</figcaption>
          </figure>
          <figure className="max-md:mx-auto max-md:w-[46%]">
            <div className={`rounded-[18px] bg-[#1F1C26] p-1.5 ${lit('android')}`}><div className="flex aspect-[9/17] flex-col gap-1.5 overflow-hidden rounded-[13px] bg-black pt-3"><Film className="aspect-video w-full"><Burst size={30} /></Film><div className="flex flex-col items-start gap-1 px-1.5"><Line who="yacine" text="I can’t" small /><Line who="rania" text="again!" small /></div></div></div>
            <figcaption className="mt-3 text-[14px] text-mist"><b className="text-cream">Upright</b> chat below</figcaption>
          </figure>
          <figure>
            <div className={`rounded-[14px] bg-[#1F1C26] p-1.5 ${lit('android')}`}><Film className="aspect-[17/9] w-full rounded-[9px]"><Burst size={30} /><Bar /></Film></div>
            <figcaption className="mt-3 flex items-center gap-2 text-[14px] text-mist"><OsLogo os="android" size={20} /><b className="text-cream">Sideways</b> all film</figcaption>
          </figure>
        </div>
      </section>

      {/* Little rescues. */}
      <section className="col pb-[clamp(72px,10vw,130px)]">
        <p className="eyebrow">when something goes wrong</p>
        <h2 className="mt-4 text-[clamp(34px,4.6vw,60px)] font-semibold leading-[1.02] tracking-[-0.035em]">Little rescues</h2>
        <div data-reveal className="mt-10 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {[
            { t: 'Someone drifts ahead', b: 'Press Sync. Whoever is ahead waits for the rest.', c: '#FFB547', d: 'M4 12a8 8 0 0 1 14-5.3M20 4v4h-4M20 12a8 8 0 0 1-14 5.3M4 20v-4h4' },
            { t: 'Wifi drops', b: 'Lamma catches you back up to the room’s second.', c: '#5FE0B0', d: 'M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.5 16a5 5 0 0 1 7 0M12 19.500v0' },
            { t: 'Someone joins late', b: 'They land on the same frame as everyone else.', c: '#B9A2FF', d: 'M12 7v5l3 2M12 3.500a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17' },
            { t: 'No copy of the film', b: 'For now, everyone opens their own copy. Getting it from a friend is coming soon.', c: '#FF9ACB', d: 'M21 3 3 10.500l7 3 3 7ZM10 13.5 21 3' },
          ].map((r) => (
            <div key={r.t} className="rounded-[24px] bg-ink p-6 ring-1 ring-white/8">
              <span className="flex h-14 w-14 items-center justify-center rounded-2xl text-ink" style={{ background: r.c }}><svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={r.d} /></svg></span>
              <h3 className="mt-5 text-[19px] font-semibold tracking-tight">{r.t}</h3>
              <p className="mt-2 text-[15px] leading-relaxed text-mist">{r.b}</p>
            </div>
          ))}
        </div>
      </section>

      {/* Every key and gesture. */}
      <section className="col pb-[clamp(72px,10vw,130px)]">
        <p className="eyebrow">keep this handy</p>
        <h2 className="mt-4 text-[clamp(34px,4.6vw,60px)] font-semibold leading-[1.02] tracking-[-0.035em]">Every key and gesture</h2>
        <div data-reveal className="mt-10 grid gap-5 lg:grid-cols-2">
          {[
            { mine: desktop, tag: desktop ? 'yours' : '', head: <><OsLogo os="mac" size={22} /><OsLogo os="windows" size={22} />Mac and Windows</>, rows: [
              [<span key="k" className="kbd">Enter</span>, 'Type a message'], [<span key="k" className="kbd">Esc</span>, 'Hide the chat'], ['Sync', 'Pauses whoever is ahead'],
              ['Reactions', 'The tray stays open: click fast to spam'], ['Chat', 'Beside the film or floating over it'], ['Skip intro', 'Skips it for the whole room']] as [React.ReactNode, string][] },
            { mine: !desktop, tag: !android ? 'soon' : desktop ? '' : 'yours', head: <><OsLogo os="android" size={22} />Android</>, rows: [
              ['Tap', 'Show or hide the controls'], ['Double-tap a side', 'Back or ahead 10 s, for everyone'], ['Hold the film', 'Reactions: slide to one, let go'],
              ['Swipe up', 'Chat over the film. Swipe right to close'], ['Pinch', 'Fill the screen or fit the picture'], ['Turn the phone', 'Upright for chat, sideways for the film']] as [React.ReactNode, string][] },
          ].map((t, i) => (
            <div key={i} className={`rounded-[24px] bg-ink p-6 ${t.mine ? 'shadow-[0_0_0_2px_#FFB547]' : 'ring-1 ring-white/8'}`}>
              <div className="flex items-center justify-between"><h3 className="flex items-center gap-2.5 text-[18px] font-semibold">{t.head}</h3>{t.tag && <span className={`rounded-full px-2.5 py-1 text-[12px] font-semibold ${t.mine ? 'bg-amber text-ink' : 'bg-white/8 text-mist'}`}>{t.tag}</span>}</div>
              <dl className="mt-4 divide-y divide-white/8">
                {t.rows.map(([k, v], j) => <div key={j} className="flex items-center gap-4 py-3"><dt className="w-[42%] text-[15px] font-semibold">{k}</dt><dd className="flex-1 text-[14.5px] text-mist">{v}</dd></div>)}
              </dl>
            </div>
          ))}
        </div>
      </section>

      <section className="col pb-10 text-center">
        <div className="flex justify-center -space-x-2">
          {(['llama', 'cat', 'cloud'] as Kind[]).map((k) => <Face key={k} kind={k} mood="happy" size={56} className="rounded-full ring-4 ring-night" />)}
          <span className="relative flex h-14 w-14 items-center justify-center rounded-full border-2 border-dashed border-amber bg-amber/10 text-[24px] text-amber"><i className="tap-ring absolute inset-0 rounded-full border-2 border-amber" />+</span>
        </div>
        <h2 className="mt-6 text-[clamp(36px,5vw,64px)] font-semibold tracking-[-0.04em]">so what we watching?</h2>
        <div className="mt-7 flex flex-wrap justify-center gap-3">
          <Link href="/download" className="press btn-amber inline-flex h-[54px] items-center gap-2.5 rounded-full px-7 text-[16px] font-semibold !text-ink"><DownloadGlyph />Get Lamma</Link>
          <Link href="/" className="press btn-ghost inline-flex h-[54px] items-center rounded-full px-6 text-[16px] font-medium !text-cream">Back to the story</Link>
        </div>
      </section>
    </main>
  );
}
