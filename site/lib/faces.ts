// The 20 characters and their 20 moods. Each face is a picture of its own in public/faces.
export const MOODS = ['idle', 'happy', 'laugh', 'wow', 'sleepy', 'love', 'sad', 'blank', 'lol', 'adore', 'shook', 'sob', 'mindblown', 'hype', 'angry', 'sus', 'smirk', 'dislike', 'shy', 'evil'] as const;
export type Mood = (typeof MOODS)[number];

export const KINDS = ['bean', 'bear', 'cactus', 'cat', 'cloud', 'ghost', 'glove', 'llama', 'moon', 'owl', 'penguin', 'popcorn', 'sheep', 'shroom', 'soda', 'spark', 'sun', 'ticket', 'tv', 'wolf'] as const;
export type Kind = (typeof KINDS)[number];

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
