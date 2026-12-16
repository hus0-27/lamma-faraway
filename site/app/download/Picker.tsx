'use client';
import { useEffect, useState } from 'react';
import { DownloadGlyph } from '@/components/landing/Hero';
import { detectOs, type Os } from '@/components/landing/useDownload';
import type { Kind, PublicRelease } from '@/lib/release';
import { mb, REPO_URL } from '@/lib/site';

type Tab = 'mac' | 'windows' | 'android';
const NAMES: Record<Os, string> = { mac: 'macOS', windows: 'Windows', android: 'Android', ios: 'iPhone', linux: 'Linux', other: 'your computer' };
const STEPS: Record<Tab, { title: string; steps: string[]; note: string }> = {
  mac: { title: 'The first time you open it', steps: ['Open the .dmg and drag Lamma into Applications.', 'Open Lamma from Applications.', 'If macOS says it can’t check the app, open System Settings › Privacy & Security and press Open Anyway. You only do this once.'], note: 'macOS asks because Lamma is a small free project that isn’t signed with an Apple certificate yet, not because anything is wrong.' },
  windows: { title: 'The first time you open it', steps: ['Run Lamma-Faraway-Setup.exe.', 'If Windows shows “Windows protected your PC”, press More info, then Run anyway.', 'Lamma opens. Allow it on private networks when Windows asks, so friends can reach your room.'], note: 'Windows warns about new apps it hasn’t seen many times. Check the SHA-256 below if you want to be sure.' },
  android: { title: 'Android is on the way', steps: ['The phone version is being built and tested now.', 'Rooms will work between phones, Macs and Windows PCs.', 'Meanwhile, send this page to your computer and watch from there.'], note: '' },
};

export function Picker({ release, soon, error }: { release: PublicRelease | null; soon?: string; error: boolean }) {
  const [found, setFound] = useState<Os>('other');
  const [tab, setTab] = useState<Tab>('mac');
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    const os = detectOs();
    setFound(os);
    setTab(os === 'windows' ? 'windows' : os === 'android' ? 'android' : 'mac');
  }, []);

  const kind: Kind | null = tab === 'mac' ? 'mac-arm' : tab === 'windows' ? 'windows' : null;
  const file = kind ? release?.files[kind] : undefined;
  const st = STEPS[tab];
  const meta = tab === 'mac' ? `macOS ${release?.macMin ?? '15'} or later · Apple silicon (M1 and newer)` : tab === 'windows' ? 'Windows 10 or 11, 64-bit' : '';
  const copy = async () => { try { await navigator.clipboard.writeText(location.origin + '/download'); setCopied(true); setTimeout(() => setCopied(false), 1800); } catch {} };

  return (
    <main className="mx-auto max-w-[1200px] px-6 pt-6 md:px-10 md:pt-12">
      {(soon || error) && (
        <p className="mb-8 rounded-2xl border border-amber/30 bg-amber/10 px-5 py-4 text-[15px] text-cream">
          {error ? 'The download list is out of reach for a moment. Try again shortly, or use the releases page on GitHub.' : 'That download isn’t built yet. Here’s everything that is.'}
        </p>
      )}
      <div className="grid gap-12 md:grid-cols-[1.15fr_1fr] md:gap-16">
        <section>
          <p className="inline-flex items-center gap-2 rounded-full bg-mint/10 px-3 py-1 text-[13px] text-mint"><span className="h-1.5 w-1.5 rounded-full bg-mint" />{found === 'other' ? 'Pick your system' : `Looks like you’re on ${NAMES[found]}`}</p>
          <h1 className="mt-6 text-[clamp(40px,6vw,76px)] font-semibold leading-[.98] tracking-[-0.045em]">{tab === 'android' ? 'Lamma for Android' : `Lamma for ${NAMES[tab]}`}</h1>
          <p className="mt-5 max-w-[44ch] text-[18px] leading-relaxed text-mist">Free, no account. Download it, open it, and invite whoever you want to watch with.</p>

          <div role="tablist" aria-label="System" className="mt-8 inline-flex rounded-full bg-ink p-1 ring-1 ring-white/8">
            {(['mac', 'windows', 'android'] as Tab[]).map((t) => (
              <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={`press rounded-full px-4 py-2 text-[14px] font-medium ${tab === t ? 'bg-cream text-ink' : 'text-mist hover:text-cream'}`}>{t === 'mac' ? 'macOS' : t === 'windows' ? 'Windows' : 'Android'}</button>
            ))}
          </div>

          <div className="mt-8">
            {kind ? (
              <>
                <a href={file ? `/get/${kind}` : release ? '#all' : `${REPO_URL}/releases/latest`} aria-disabled={!!release && !file} className={`press inline-flex h-[60px] items-center gap-3 rounded-full px-8 text-[17px] font-semibold ${file || !release ? 'btn-amber' : 'cursor-default bg-ink-2 text-dim'}`}>
                  <DownloadGlyph />{file || !release ? `Download for ${NAMES[tab]}` : 'Not built yet'}
                </a>
                <p className="tc mt-4">{[release?.version, file && mb(file.size), meta].filter(Boolean).join(' · ')}</p>
              </>
            ) : (
              <button onClick={copy} className="press btn-ghost inline-flex h-[56px] items-center rounded-full px-7 text-[16px] font-semibold">{copied ? 'Link copied' : 'Copy this page’s link'}</button>
            )}
          </div>
        </section>

        <section className="self-start rounded-[26px] bg-ink p-7 ring-1 ring-white/8">
          <h2 className="text-[18px] font-semibold">{st.title}</h2>
          <ol className="mt-5 space-y-4">
            {st.steps.map((s, i) => (
              <li key={i} className="flex gap-4 text-[15px] leading-relaxed text-mist"><span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-white/6 font-mono text-[13px] text-cream">{i + 1}</span>{s}</li>
            ))}
          </ol>
          {st.note && <p className="mt-6 border-t border-white/8 pt-5 text-[13px] leading-relaxed text-dim">{st.note}</p>}
        </section>
      </div>

      <section id="all" className="mt-24">
        <h2 className="text-[26px] font-semibold tracking-tight">Every version</h2>
        <div className="mt-6 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {([
            { k: 'mac-arm', name: 'macOS · Apple silicon', sub: `M1 and newer · macOS ${release?.macMin ?? '15'}+`, action: 'Download .dmg' },
            { k: 'mac-intel', name: 'macOS · Intel', sub: 'Intel Macs', action: 'Download .dmg' },
            { k: 'windows', name: 'Windows · installer', sub: 'Windows 10 and 11 · 64-bit', action: 'Download .exe' },
            { k: 'windows-zip', name: 'Windows · no install', sub: 'Unzip and run', action: 'Download .zip' },
            { k: 'android', name: 'Android', sub: 'Phones and tablets', action: 'On the way' },
            { k: null, name: 'Linux', sub: 'Build from source with Rust and mpv', action: 'Source code' },
          ] as { k: Kind | null; name: string; sub: string; action: string }[]).map((v) => {
            const f = v.k ? release?.files[v.k] : undefined;
            const href = v.k ? (f ? `/get/${v.k}` : !release && v.k !== 'android' ? `${REPO_URL}/releases/latest` : undefined) : REPO_URL;
            const Tag = href ? 'a' : 'div';
            return (
              <Tag key={v.name} {...(href ? { href } : {})} className={`press flex min-h-[132px] flex-col gap-1.5 rounded-[22px] bg-ink p-5 ring-1 ring-white/8 ${href ? 'hover:ring-white/20' : 'opacity-70'}`}>
                <span className="text-[16px] font-semibold">{v.name}</span>
                <span className="text-[14px] text-dim">{v.sub}{f ? ` · ${mb(f.size)}` : ''}</span>
                <span className={`mt-auto text-[14px] font-semibold ${href ? 'text-amber' : 'text-dim'}`}>{release && v.k && !f && v.k !== 'android' ? 'Not built yet' : v.action}</span>
              </Tag>
            );
          })}
        </div>
        {file?.sha256 && (
          <div className="mt-8 rounded-[22px] bg-ink p-5 ring-1 ring-white/8">
            <p className="text-[15px] font-semibold">Check your download</p>
            <p className="mt-2 break-all font-mono text-[12px] text-dim">SHA-256 {file.sha256}</p>
          </div>
        )}
        <p className="mt-8 flex flex-wrap gap-6 text-[15px]"><a href={`${REPO_URL}/releases`}>All releases</a><a href={REPO_URL}>Build from source</a></p>
      </section>
    </main>
  );
}
