/** A scene's heading: a small numbered kicker, one plain sentence, one line of detail. */
export function SectionHead({ n, kicker, title, children, center }: { n: string; kicker: string; title: string; children?: React.ReactNode; center?: boolean }) {
  return (
    <header data-head className={`mx-auto max-w-[1240px] px-6 md:px-10 ${center ? 'text-center' : ''}`}>
      <p className="eyebrow"><span className="text-dim">{n}</span>&ensp;{kicker}</p>
      <h2 className={`mt-4 text-[clamp(34px,4.6vw,64px)] font-semibold leading-[1.02] tracking-[-0.035em] text-balance ${center ? 'mx-auto max-w-[18ch]' : 'max-w-[16ch]'}`}>{title}</h2>
      {children && <p className={`mt-5 text-[clamp(16px,1.35vw,19px)] leading-[1.55] text-mist text-pretty ${center ? 'mx-auto max-w-[52ch]' : 'max-w-[46ch]'}`}>{children}</p>}
    </header>
  );
}
