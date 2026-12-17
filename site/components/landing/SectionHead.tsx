/** A scene's heading: a small numbered kicker, one plain sentence, one line of detail. Left-aligned in the content column. */
export function SectionHead({ n, kicker, title, children }: { n: string; kicker: string; title: string; children?: React.ReactNode }) {
  return (
    <header data-head className="col">
      <p className="eyebrow"><span className="text-dim">{n}</span>&ensp;{kicker}</p>
      <h2 className="mt-4 max-w-[17ch] text-[clamp(34px,4.4vw,62px)] font-semibold leading-[1.02] tracking-[-0.035em] text-balance">{title}</h2>
      {children && <p className="mt-5 max-w-[46ch] text-[clamp(16px,1.35vw,19px)] leading-[1.55] text-mist text-pretty">{children}</p>}
    </header>
  );
}
