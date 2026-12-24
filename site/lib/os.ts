export type Os = 'mac' | 'windows' | 'android' | 'ios' | 'linux' | 'other';

/** The visitor's system, from their browser's name. An iPad calls itself a Mac; only its touch screen gives it away. */
export function osOf(ua: string, touch = 0): Os {
  if (/Android/i.test(ua)) return 'android';
  if (/iPhone|iPad|iPod/i.test(ua) || (/Mac/i.test(ua) && touch > 1)) return 'ios';
  if (/Mac/i.test(ua)) return 'mac';
  if (/Win/i.test(ua)) return 'windows';
  if (/Linux/i.test(ua)) return 'linux';
  return 'other';
}
