// `npm run dev` needs eval for the framework's own error screen; the built site does not.
const dev = process.env.NODE_ENV !== 'production';
// Vercel draws its comment toolbar on preview pages (never on the real site); it comes from vercel.live.
const preview = process.env.VERCEL_ENV === 'preview';
const toolbar = (...more) => (preview ? ' https://vercel.live' + more.map((m) => ' ' + m).join('') : '');

// What a page may load, and from where. Next.js writes small inline scripts into every page, so scripts need
// 'unsafe-inline' for the pages to stay ready-made; styles need it for the style="" attributes in the HTML.
// Pictures come from the site itself and, on an invite, the film's poster from TMDB. Nobody may frame the site.
export const policy = [
  "default-src 'self'",
  `script-src 'self' 'unsafe-inline'${dev ? " 'unsafe-eval'" : ''}${toolbar()}`,
  `style-src 'self' 'unsafe-inline'${toolbar()}`,
  `img-src 'self' data: https://image.tmdb.org${toolbar('https://vercel.com', 'blob:')}`,
  `font-src 'self'${toolbar('https://assets.vercel.com')}`,
  `connect-src 'self'${toolbar('wss://ws-us3.pusher.com')}`,
  `frame-src ${preview ? 'https://vercel.live' : "'none'"}`,
  "object-src 'none'",
  "base-uri 'self'",
  "form-action 'self'",
  "frame-ancestors 'none'",
].join('; ');

/** @type {import('next').NextConfig} */
const config = {
  poweredByHeader: false,
  images: { formats: ['image/avif', 'image/webp'] },
  outputFileTracingIncludes: { '/api/og': ['./public/og/**', './public/favicon-ink.png'] },
  async headers() {
    return [
      { source: '/b/:path*', headers: [{ key: 'Cache-Control', value: 'public, max-age=31536000, immutable' }] },
      { source: '/faces/:path*', headers: [{ key: 'Cache-Control', value: 'public, max-age=31536000, immutable' }] },
      { source: '/:path*', headers: [
        { key: 'Content-Security-Policy', value: policy },
        { key: 'X-Frame-Options', value: 'DENY' },
        { key: 'Permissions-Policy', value: 'camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=(), hid=(), midi=(), accelerometer=(), gyroscope=(), magnetometer=(), display-capture=()' },
        { key: 'X-Content-Type-Options', value: 'nosniff' },
        { key: 'Referrer-Policy', value: 'strict-origin-when-cross-origin' },
      ] },
    ];
  },
};
export default config;
