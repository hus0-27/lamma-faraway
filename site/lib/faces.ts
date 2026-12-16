// The 20 characters, each a sprite sheet of 20 moods (256 px a cell), from the design system.
export const MOODS = ['idle', 'happy', 'laugh', 'wow', 'sleepy', 'love', 'sad', 'blank', 'lol', 'adore', 'shook', 'sob', 'mindblown', 'hype', 'angry', 'sus', 'smirk', 'dislike', 'shy', 'evil'] as const;
export type Mood = (typeof MOODS)[number];

export const SHEETS = {
  bean: '12ce3033505d8646ade4a7e9c61a4e53', bear: '08e3dc4e96279ebc06f0356091942a30', cactus: '0d852c95d85880b16eac6d5006736e99',
  cat: '133f8a53a0f3dc2b9aed29a707d60f66', cloud: 'a7ac84f0dd03e21f14adf9ae716c1514', ghost: '635130bec75e2ffeb23a2770f42f1820',
  glove: '7d99ebbdd5bb5eb97766cc4f71f1223b', llama: 'd48f067d8a7598d25fc230fdaee4c179', moon: '7258a0bf3c9a133d716fe961c2759843',
  owl: 'aa0bbf4ddda5504b73b126ba5bb1f79e', penguin: '8cc1b067060e54cb62796abd2e98b1f5', popcorn: '69f883cfd21fb1e68237dd48d7b19bb7',
  sheep: '6f2a45976f225fc79ddf3d7ec50e0ec8', shroom: 'dc1bbcc8bc61cfce1ae2f654d4795df5', soda: '2f8d1d9b1f9be08552d8eb0fd6121b9b',
  spark: 'b131b9427f18298ca99ab5cc065d7415', sun: 'e82b4119a777583f98b4b4fdc26735ef', ticket: 'e17c4e5aca8b579e2efe23f59dcd0c12',
  tv: '36b6ae451f23ca9b8489673c491890bf', wolf: 'd4989f0c62f10eefd3c935063f35a287',
} as const;
export type Kind = keyof typeof SHEETS;
export const KINDS = Object.keys(SHEETS) as Kind[];

/** The friends in the story, the same people all the way down the page. */
export const CAST = {
  hussam: { name: 'Hussam', kind: 'llama', city: 'Kuala Lumpur', device: 'MacBook', ink: '#FFB547' },
  yacine: { name: 'Yacine', kind: 'cat', city: 'Constantine', device: 'Windows PC', ink: '#FF7A93' },
  rania: { name: 'Rania', kind: 'cloud', city: 'Montréal', device: 'Android phone', ink: '#7CC4FF' },
  amine: { name: 'Amine', kind: 'penguin', city: 'Lyon', device: 'Android tablet', ink: '#5FE0B0' },
  lina: { name: 'Lina', kind: 'owl', city: 'Seoul', device: 'iPad, soon', ink: '#B9A2FF' },
  sami: { name: 'Sami', kind: 'ghost', city: 'São Paulo', device: 'Windows laptop', ink: '#F2EBDD' },
} as const satisfies Record<string, { name: string; kind: Kind; city: string; device: string; ink: string }>;
export type Who = keyof typeof CAST;
