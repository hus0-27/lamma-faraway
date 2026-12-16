import { downloadUrl, latest, type Kind } from '@/lib/release';

// GET /get/<kind> (mac-arm, mac-intel, windows, windows-zip, android): sends the browser to that
// file in the latest release. A file that isn't built yet goes back to the download page.
export async function GET(req: Request, { params }: { params: Promise<{ file: string }> }) {
  const kind = (await params).file.toLowerCase() as Kind;
  const back = (q: string) => Response.redirect(new URL(`/download?${q}`, req.url), 302);
  try {
    const file = (await latest()).files[kind];
    if (!file) return back('soon=' + encodeURIComponent(kind));
    return new Response(null, { status: 302, headers: { Location: await downloadUrl(file), 'Cache-Control': 'no-store' } });
  } catch {
    return back('error=1');
  }
}
