'use client';
import { useEffect, useState } from 'react';
import { osOf, type Os } from '@/lib/os';
import type { Kind, PublicRelease } from '@/lib/release';
import { mb } from '@/lib/site';

export const detectOs = (): Os => osOf(navigator.userAgent, navigator.maxTouchPoints);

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
  const kind: Kind | null = os === 'mac' ? (intel ? 'mac-intel' : 'mac-arm') : os === 'windows' || os === 'android' ? os : null;
  const file = kind && release?.files[kind];
  const chip = !release?.files['mac-intel'] ? APPLE_ONLY : intel ? 'Intel' : 'Apple chip';
  const label = os === 'mac' && (file || !intel) ? 'Download for macOS' : os === 'windows' ? 'Download for Windows' : os === 'android' && file ? 'Download for Android' : 'Get Lamma';
  const href = file ? `/get/${kind}` : '/download';
  const meta = file
    ? [release?.version, mb(file.size), os === 'mac' ? `macOS ${release?.macMin}+, ${chip}` : os === 'windows' ? 'Windows 10 and 11' : 'Android'].filter(Boolean).join(' · ')
    : intel ? `Mac: ${APPLE_ONLY}`
    : os !== 'android' && os !== 'ios' ? 'Free for Mac and Windows'
    : release?.files.android ? 'For Mac, Windows and Android' : 'For Mac and Windows. Android soon.';
  return { os, href, label, meta, help: (started && file && FIRST_OPEN[os]) || null, start: () => setStarted(true) };
}
export type Download = ReturnType<typeof useDownload>;
