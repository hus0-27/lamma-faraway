import type { Kind, Mood } from '@/lib/faces';

/** Where a character's face in one mood lives: 160 px, sharp up to 80 px on a retina screen. The happy faces shown larger (the opening's windows, the party guide) are 256 px. Cut from the design system's sheets. */
export const faceSrc = (kind: Kind, mood: Mood) => `/faces/${kind}-${mood}.webp`;

/** One character's face in one mood. Only the moods on the page are fetched, not the whole sheet. */
export function Face({ kind, mood = 'happy', size = 40, className, style, label }: {
  kind: Kind; mood?: Mood; size?: number; className?: string; style?: React.CSSProperties; label?: string;
}) {
  return (
    <span
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      data-face=""
      className={className}
      style={{
        display: 'inline-block', flex: 'none', width: size, height: size,
        backgroundImage: `url(${faceSrc(kind, mood)})`,
        backgroundSize: '100% 100%',
        ...style,
      }}
    />
  );
}
