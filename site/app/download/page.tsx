import type { Metadata } from 'next';
import { headers } from 'next/headers';
import { PageShell } from '@/components/PageShell';
import { osOf } from '@/lib/os';
import { publicRelease } from '@/lib/release';
import { Picker } from './Picker';

export const metadata: Metadata = { title: 'Download', description: 'Lamma for macOS and Windows. Free, no account.' };
export const revalidate = 300;

export default async function Download({ searchParams }: { searchParams: Promise<{ soon?: string; error?: string }> }) {
  const [release, q, h] = await Promise.all([publicRelease(), searchParams, headers()]);
  return (
    <PageShell>
      <Picker release={release} os={osOf(h.get('user-agent') ?? '')} soon={q.soon} error={!!q.error} />
    </PageShell>
  );
}
