import { Face } from './Face';
import { LogoMark } from './Logo';

/** The invite as a cinema ticket: a cream card, the film's poster tilted on its stub, the room on the right. */
export function InviteTicket({ host = 'Hussam', film = 'The Long Ridge', note = 'tonight, 21:30 · friday film night', people = 3, code = '7KQ2-LMA9', poster = '/art/p-poster.webp' }: {
  host?: string; film?: string; note?: string; people?: number; code?: string; poster?: string;
}) {
  const faces = (['llama', 'cat', 'cloud'] as const).slice(0, Math.max(1, Math.min(3, people)));
  // A ticket's shape (held open by the ::before) is only the starting point: a long title makes it taller, and never spills out.
  return (
    <div data-ticket className="relative flex w-full rounded-[clamp(20px,3vw,32px)] bg-cream text-ink before:pt-[60%] before:content-[''] sm:before:pt-[43%]">
      <div className="relative flex w-[32%] shrink-0 items-center justify-center p-[4%]">
        <div data-stub className="relative aspect-[2/3] w-full -rotate-[4deg] overflow-hidden rounded-[clamp(10px,1.4vw,16px)] bg-ink shadow-[0_18px_40px_-14px_rgba(0,0,0,.6)]">
          <img src={poster} alt="" className="absolute inset-0 h-full w-full object-cover" />
        </div>
      </div>
      <svg className="absolute left-[32%] top-[7%] h-[86%] w-[3px] overflow-visible" preserveAspectRatio="none" viewBox="0 0 3 100" aria-hidden="true">
        <line data-perf x1="1.5" y1="0" x2="1.5" y2="100" stroke="#B9B0A2" strokeWidth="2.5" strokeDasharray="5 6" vectorEffect="non-scaling-stroke" />
      </svg>
      <div className="flex min-w-0 flex-1 flex-col px-[5.5%] py-[5.5%]">
        <div className="flex items-center gap-2 text-[clamp(12px,1.4vw,17px)] font-semibold"><LogoMark size={26} color="#16131C" bg="#F2EBDD" />Lamma · invite</div>
        <p className="mt-[5%] text-[clamp(13px,1.7vw,21px)] text-[#4A4553]">{host ? `${host} invites you to watch` : 'You’re invited to watch'}</p>
        <p className="mt-1 text-[clamp(24px,4.4vw,56px)] font-semibold leading-[1] tracking-[-0.035em] text-balance [overflow-wrap:anywhere]">{film}</p>
        {note && <p className="mt-2 text-[clamp(12px,1.5vw,19px)] text-[#4A4553]">{note}</p>}
        <div className="mt-auto flex flex-wrap items-center justify-between gap-3 pt-[9%] sm:pt-[6%]">
          <span className="flex items-center gap-2.5 text-[clamp(12px,1.4vw,17px)] text-[#4A4553]">
            <span className="flex -space-x-2">{faces.map((k, i) => (
              <span key={k} className="relative inline-flex">
                {i === 0 && <Crown />}
                <Face kind={k} mood="happy" size={38} className="rounded-full ring-2 ring-cream" />
              </span>
            ))}</span>
            {people > 0 ? `${people} already in` : 'room open'}
          </span>
          <span className="rounded-full bg-ink px-4 py-2 font-mono text-[clamp(13px,1.5vw,19px)] font-medium tracking-[0.06em] text-cream">{code}</span>
        </div>
      </div>
    </div>
  );
}

/** The host's crown, worn over their face. */
export function Crown({ size = 18 }: { size?: number }) {
  return (
    <svg aria-label="host" role="img" width={size} height={size * 0.8} viewBox="0 0 20 16" className="absolute -top-[9px] left-1/2 z-10 -translate-x-1/2 -rotate-12 drop-shadow-[0_1px_1px_rgba(0,0,0,.35)]">
      <path d="M2 13.5 1 4l5 4 4-6.5L14 8l5-4-1 9.5Z" fill="#FFB547" stroke="#8A5A12" strokeWidth="1" strokeLinejoin="round" />
    </svg>
  );
}
