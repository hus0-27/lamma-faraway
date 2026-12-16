import { publicRelease } from '@/lib/release';

// GET /api/release: the version, sizes and checksums the download page shows.
export async function GET() {
  const rel = await publicRelease();
  if (!rel) return Response.json({ error: 'The release list is out of reach right now.' }, { status: 502, headers: { 'Cache-Control': 's-maxage=30' } });
  return Response.json(rel, { headers: { 'Cache-Control': 's-maxage=300, stale-while-revalidate=3600' } });
}
