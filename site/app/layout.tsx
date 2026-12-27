import type { Metadata, Viewport } from 'next';
import { IBM_Plex_Mono, IBM_Plex_Sans } from 'next/font/google';
import './globals.css';

const sans = IBM_Plex_Sans({ subsets: ['latin'], weight: ['400', '500', '600', '700'], variable: '--font-plex-sans', display: 'swap' });
const mono = IBM_Plex_Mono({ subsets: ['latin'], weight: ['400', '500'], variable: '--font-plex-mono', display: 'swap' });

import { SITE } from '@/lib/site';
const blurb = 'Watch your own films together, on the same second, from anywhere. Free, private, no account.';

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: { default: 'Lamma Faraway · so what we watching', template: '%s · Lamma Faraway' },
  description: blurb,
  icons: { icon: '/favicon.svg', apple: '/apple-touch-icon.png' },
  openGraph: { siteName: 'Lamma Faraway', title: 'Lamma Faraway · so what we watching', description: blurb, images: [{ url: '/api/og?home=2', width: 1200, height: 630 }], type: 'website' },
  twitter: { card: 'summary_large_image' },
};
export const viewport: Viewport = { themeColor: '#0E0D12', colorScheme: 'dark' };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${sans.variable} ${mono.variable}`}>
      <body className="grain bg-night text-cream">{children}</body>
    </html>
  );
}
