'use client';
import { useEffect, useState } from 'react';
import type { PublicRelease } from '@/lib/release';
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

/** The one button that matters: the right file for this visitor, or the download page. */
export function useDownload(release: PublicRelease | null) {
  const [os, setOs] = useState<Os>('other');
  useEffect(() => setOs(detectOs()), []);
  const kind = os === 'mac' ? 'mac-arm' : os === 'windows' ? 'windows' : null;
  const file = kind && release?.files[kind];
  const label = os === 'mac' ? 'Download for macOS' : os === 'windows' ? 'Download for Windows' : 'Get Lamma';
  const href = file ? `/get/${kind}` : '/download';
  const meta = file
    ? [release?.version, mb(file.size), os === 'mac' ? `macOS ${release?.macMin}+, Apple silicon` : 'Windows 10 and 11'].filter(Boolean).join(' · ')
    : os === 'android' || os === 'ios' ? 'Lamma runs on Mac and Windows. Android is on the way.' : 'Free for Mac and Windows';
  return { os, href, label, meta };
}
