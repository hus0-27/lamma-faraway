'use client';

/** The page's curtain. The splash lifts it once the opening picture is in; the hero waits for it to make its entrance. */
let open: () => void;
export const curtain = new Promise<void>((done) => { open = done; });
export const liftCurtain = () => open();
