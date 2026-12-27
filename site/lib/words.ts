// Words that arrive in a link (a host's name, a film's title, a note) before they are shown.

/** The first value when a link gives the same name twice (`?h=a&h=b`). */
export const first = (v: string | string[] | undefined | null): string => (Array.isArray(v) ? v[0] : v) || '';

/**
 * At most `n` letters of what the link says: line breaks and other control characters become
 * spaces, and the marks that turn the writing direction around are dropped, so a link cannot make
 * its words read as other words. Letters are never cut in half.
 */
export function said(v: string | string[] | undefined | null, n: number): string {
  const text = first(v).replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ').replace(/[\u202a-\u202e\u2066-\u2069]/g, '').trim();
  return Array.from(text).slice(0, n).join('').trim();
}

/** `%41` read as `A`; what is not written that way stays as it is. */
export function plain(v: string): string {
  try { return decodeURIComponent(v); } catch { return v; }
}

/** The room code in a link: letters and digits only. */
export const roomCode = (v: string | string[] | undefined | null): string => plain(first(v)).replace(/[^A-Za-z0-9]/g, '').slice(0, 4000);

/** A TMDB poster path from the link, or nothing if it isn't shaped like one. */
export const posterPath = (v: string | string[] | undefined | null): string => (/^\/[A-Za-z0-9]{6,40}\.(jpg|png)$/.test(first(v)) ? first(v) : '');

/** How many people the link says are in the room: 0 to 99. */
export const headcount = (v: string | string[] | undefined | null): number => Math.max(0, Math.min(99, parseInt(first(v), 10) || 0));
