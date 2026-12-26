import type { Metadata } from 'next';
import { PageShell } from '@/components/PageShell';
import { publicRelease } from '@/lib/release';
import { Guide } from './Guide';

export const metadata: Metadata = {
  title: 'Cross-platform party guide',
  description: 'One room, everyone on their own screen: how to watch together on Mac, Windows and Android with Lamma.',
};

export const revalidate = 300;

export default async function Party() {
  const release = await publicRelease();
  return (
    <PageShell>
      <Guide android={!!release?.files.android} />
    </PageShell>
  );
}
