import { Landing } from '@/components/landing/Landing';
import { publicRelease } from '@/lib/release';

export const revalidate = 300;

export default async function Home() {
  const release = await publicRelease();
  return <Landing release={release} />;
}
