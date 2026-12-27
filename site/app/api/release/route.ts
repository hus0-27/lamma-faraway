import { publicRelease, seal } from '@/lib/release';

// GET /api/release: the version, sizes and checksums the download page shows, and beside them
// the sealed list the app goes by when it offers an update (`sealed` and `seal`).
export async function GET() {
  const [rel, sealed] = await Promise.all([publicRelease(), seal()]);
  if (!rel) return Response.json({ error: 'The release list is out of reach right now.' }, { status: 502, headers: { 'Cache-Control': 's-maxage=30' } });
  return Response.json({ ...rel, ...(sealed ?? {}) }, { headers: { 'Cache-Control': 's-maxage=300, stale-while-revalidate=3600' } });
}
