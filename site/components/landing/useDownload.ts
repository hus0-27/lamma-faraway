'use client';
import { useEffect, useState } from 'react';
import type { Kind, PublicRelease } from '@/lib/release';
import { mb } from '@/lib/site';

export type Os = 'mac' | 'windows' | 'android' | 'ios' | 'linux' | 'other';

export function detectOs(): Os {
  const ua = navigator.userAgent;
  if (/Android/i.test(ua)) return 'android';
  if (/iPhone|iPad|iPod/i.test(ua)) return 'ios';
  if (/Mac/i.test(ua)) return 'mac';
  if (/Win/i.test(ua)) return 'windows';
  if (/Linux/i.test(ua)) return 'linux';
  return 'other';
}

/** Whether this Mac has an Intel chip. Chrome and Edge say; Safari and Firefox don't, and count as no. */
export async function isIntelMac(): Promise<boolean> {
  const uaData = (navigator as unknown as { userAgentData?: { getHighEntropyValues?: (k: string[]) => Promise<{ architecture?: string }> } }).userAgentData;
  try { return detectOs() === 'mac' && (await uaData?.getHighEntropyValues?.(['architecture']))?.architecture === 'x86'; } catch { return false; }
}

/** Said wherever a Mac is offered, for as long as the release has no Intel file. */
export const APPLE_ONLY = 'Apple chip only for now';

// The one step that stops people, shown under the button once the file is on its way.
const FIRST_OPEN: Partial<Record<Os, string>> = {
  mac: 'If macOS stops it the first time: System Settings › Privacy & Security › Open Anyway.',
  windows: 'If Windows stops it the first time: More info › Run anyway.',
};

/** The one button that matters: the right file for this visitor, or the download page. */
export function useDownload(release: PublicRelease | null) {
  const [os, setOs] = useState<Os>('other');
  const [intel, setIntel] = useState(false);
  const [started, setStarted] = useState(false);
  useEffect(() => { setOs(detectOs()); isIntelMac().then(setIntel); }, []);
  const kind: Kind | null = os === 'mac' ? (intel ? 'mac-intel' : 'mac-arm') : os === 'windows' ? 'windows' : null;
  const file = kind && release?.files[kind];
  const chip = !release?.files['mac-intel'] ? APPLE_ONLY : intel ? 'Intel' : 'Apple chip';
  const label = os === 'mac' && (file || !intel) ? 'Download for macOS' : os === 'windows' ? 'Download for Windows' : 'Get Lamma';
  const href = file ? `/get/${kind}` : '/download';
  const meta = file
    ? [release?.version, mb(file.size), os === 'mac' ? `macOS ${release?.macMin}+, ${chip}` : 'Windows 10 and 11'].filter(Boolean).join(' · ')
    : intel ? `Mac: ${APPLE_ONLY}`
    : os === 'android' || os === 'ios' ? 'Lamma runs on Mac and Windows. Android is on the way.' : 'Free for Mac and Windows';
  return { os, href, label, meta, help: (started && file && FIRST_OPEN[os]) || null, start: () => setStarted(true) };
}
export type Download = ReturnType<typeof useDownload>;
