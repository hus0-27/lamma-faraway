import type { Metadata } from 'next';
import { PageShell } from '@/components/PageShell';
import { Guide } from './Guide';

export const metadata: Metadata = {
  title: 'Cross-platform party guide',
  description: 'One room, everyone on their own screen: how to watch together on Mac, Windows and Android with Lamma.',
};

export default function Party() {
  return (
    <PageShell>
      <Guide />
    </PageShell>
  );
}
