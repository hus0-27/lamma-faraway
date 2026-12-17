/** The three systems' marks, for the download tiles and the "I'm on" switch. */
export type OsName = 'mac' | 'windows' | 'android';

export function OsLogo({ os, size = 24, className }: { os: OsName; size?: number; className?: string }) {
  if (os === 'mac') return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701" />
    </svg>
  );
  if (os === 'windows') return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M2 3.5h9.4v8.1H2zM12.6 3.5H22v8.1h-9.4zM2 12.4h9.4v8.1H2zM12.6 12.4H22v8.1h-9.4z" />
    </svg>
  );
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M6.4 5.2 4.9 2.7a.45.45 0 0 1 .78-.45l1.55 2.6A10.4 10.4 0 0 1 12 3.8c1.7 0 3.3.4 4.77 1.05l1.55-2.6a.45.45 0 0 1 .78.45L17.6 5.2C20.3 6.8 22 9.6 22.2 13H1.8C2 9.6 3.7 6.8 6.4 5.200ZM7.3 10.300a1 1 0 1 0 0-2 1 1 0 0 0 0 2Zm9.4 0a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z" transform="translate(0 4)" />
    </svg>
  );
}
export const OS_NAMES: Record<OsName, string> = { mac: 'macOS', windows: 'Windows', android: 'Android' };
