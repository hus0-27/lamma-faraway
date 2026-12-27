const PAINTINGS = [
  { file: 'the-crash-at-the-door', name: 'The crash at the door' },
  { file: 'we-saved-you-a-seat', name: 'We saved you a seat' },
  { file: 'the-llama-is-late', name: 'The llama is late' },
  { file: 'the-llama-and-the-cable', name: 'The llama and the cable' },
  { file: 'before-the-film', name: 'Before the film' },
];

/** Lamma's five paintings to take home: 3840 × 2160 for a computer, 1440 × 2560 for a phone. */
export function Wallpapers() {
  return (
    <section id="wallpapers" className="mx-auto mt-20 max-w-[980px]">
      <h2 className="text-[28px] font-semibold tracking-tight">Wallpapers to take home</h2>
      <ul className="mt-5 grid gap-x-5 gap-y-7 sm:grid-cols-6">
        {PAINTINGS.map(({ file, name }, i) => (
          <li key={file} className={i < 2 ? 'sm:col-span-3' : 'sm:col-span-2'}>
            <img src={`/art/wall-${file}.webp`} alt="" width={960} height={540} loading="lazy" draggable={false} className="h-auto w-full rounded-[22px] ring-1 ring-white/8" />
            <h3 className="mt-4 text-[16px] font-semibold">{name}</h3>
            <p className="flex gap-x-6 text-[15px] font-semibold text-mist [&>a]:inline-flex [&>a]:min-h-[44px] [&>a]:items-center">
              <a href={`/wallpapers/lamma-${file}-4k.jpg`} download aria-label={`${name}, for a computer`} className="hover:text-cream">For a computer</a>
              <a href={`/wallpapers/lamma-${file}-phone.jpg`} download aria-label={`${name}, for a phone`} className="hover:text-cream">For a phone</a>
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
