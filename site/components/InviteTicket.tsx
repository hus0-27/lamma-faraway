import { CAST } from '@/lib/faces';
import { Face } from './Face';
import { LogoMark } from './Logo';

/** The invite as a cinema ticket: the film's poster as the stub, the room on the right. */
export function InviteTicket({ host = 'Hussam', film = 'The Long Ridge', note = 'tonight, 21:30 · friday film night', people = 3, code = '7KQ2-LMA9', cut = true }: {
  host?: string; film?: string; note?: string; people?: number; code?: string; cut?: boolean;
}) {
  const faces = (['llama', 'cat', 'cloud'] as const).slice(0, Math.max(1, Math.min(3, people)));
  return (
    <div data-ticket className="relative flex w-full overflow-visible rounded-[28px] text-ink">
      <div data-stub className="relative w-[34%] shrink-0 overflow-hidden rounded-l-[28px] rounded-r-[10px] bg-black">
        <img src="/b/4bb9c386e3b158fd9f58b8a9b8a9d8f1.webp" alt="" className="absolute inset-0 h-full w-full object-cover" />
        <div className="absolute inset-0 bg-gradient-to-t from-black/50 to-transparent" />
      </div>
      {cut && (
        <svg className="absolute left-[34%] top-3 h-[calc(100%-24px)] w-[3px] -translate-x-1/2 overflow-visible" preserveAspectRatio="none" viewBox="0 0 3 100" aria-hidden="true">
          <line data-perf x1="1.5" y1="0" x2="1.5" y2="100" stroke="#CFC8D8" strokeWidth="3" strokeDasharray="4 5" vectorEffect="non-scaling-stroke" />
        </svg>
      )}
      <div className="flex min-w-0 flex-1 flex-col rounded-l-[10px] rounded-r-[28px] bg-cream px-[6%] py-[5.5%]">
        <div className="flex items-center gap-2 text-[clamp(12px,1.4vw,17px)] font-semibold"><LogoMark size={22} color="#16131C" bg="#F2EBDD" />Lamma · invite</div>
        <p className="mt-[5%] text-[clamp(13px,1.7vw,21px)] text-[#4A4553]">{host ? `${host} invites you to watch` : 'You’re invited to watch'}</p>
        <p className="mt-1 text-[clamp(26px,4.6vw,58px)] font-semibold leading-[1] tracking-[-0.035em] text-balance">{film}</p>
        {note && <p className="mt-2 text-[clamp(12px,1.5vw,19px)] text-[#4A4553]">{note}</p>}
        <div className="mt-auto flex flex-wrap items-center justify-between gap-3 pt-[6%]">
          <span className="flex items-center gap-2.5 text-[clamp(12px,1.4vw,17px)] text-[#4A4553]">
            <span className="flex -space-x-2">{faces.map((k) => <Face key={k} kind={k} mood="happy" size={34} className="rounded-full ring-2 ring-cream" />)}</span>
            {people > 0 ? `${people} already in` : 'room open'}
          </span>
          <span className="rounded-full bg-ink px-4 py-2 font-mono text-[clamp(13px,1.5vw,19px)] font-medium tracking-[0.06em] text-cream">{code}</span>
        </div>
      </div>
    </div>
  );
}
export { CAST };
