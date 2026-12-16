export const SITE = process.env.NEXT_PUBLIC_SITE_URL || 'https://lamma-faraway.vercel.app';
export const REPO_URL = 'https://github.com/hus0-27/lamma-faraway';
export const FILM = { title: 'The Long Ridge', length: 6720 }; // 1:52:00

/** 4005 → "1:06:45" */
export function hms(s: number) {
  s = Math.max(0, Math.floor(s));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60;
  return `${h}:${String(m).padStart(2, '0')}:${String(x).padStart(2, '0')}`;
}
export const mb = (n?: number) => (n ? `${Math.round(n / 1048576)} MB` : '');
