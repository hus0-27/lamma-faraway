

/** @type {import('next').NextConfig} */
const config = {
  images: { formats: ['image/avif', 'image/webp'] },
  outputFileTracingIncludes: { '/api/og': ['./public/og/**', './public/favicon-ink.png'] },
  async headers() {
    return [
      { source: '/b/:path*', headers: [{ key: 'Cache-Control', value: 'public, max-age=31536000, immutable' }] },
      { source: '/faces/:path*', headers: [{ key: 'Cache-Control', value: 'public, max-age=31536000, immutable' }] },
      { source: '/:path*', headers: [
        { key: 'X-Content-Type-Options', value: 'nosniff' },
        { key: 'Referrer-Policy', value: 'strict-origin-when-cross-origin' },
      ] },
    ];
  },
};
export default config;
