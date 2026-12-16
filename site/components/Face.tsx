import { MOODS, SHEETS, type Kind, type Mood } from '@/lib/faces';

/** One character's face in one mood, cut from its sprite sheet. */
export function Face({ kind, mood = 'happy', size = 40, className, style, label }: {
  kind: Kind; mood?: Mood; size?: number; className?: string; style?: React.CSSProperties; label?: string;
}) {
  const i = Math.max(0, MOODS.indexOf(mood));
  return (
    <span
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      className={className}
      style={{
        display: 'inline-block', flex: 'none', width: size, height: size,
        backgroundImage: `url(/b/${SHEETS[kind]}.webp)`,
        backgroundSize: `${MOODS.length * 100}% 100%`,
        backgroundPosition: `${(i / (MOODS.length - 1)) * 100}% 0`,
        ...style,
      }}
    />
  );
}
