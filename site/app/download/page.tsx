import type { Metadata } from 'next';
import { PageShell } from '@/components/PageShell';
import { publicRelease } from '@/lib/release';
import { Picker } from './Picker';

export const metadata: Metadata = { title: 'Download', description: 'Lamma for macOS and Windows. Free, no account.' };
export const revalidate = 300;

export default async function Download({ searchParams }: { searchParams: Promise<{ soon?: string; error?: string }> }) {
  const [release, q] = await Promise.all([publicRelease(), searchParams]);
  return (
    <PageShell>
      <Picker release={release} soon={q.soon} error={!!q.error} />
    </PageShell>
  );
}
