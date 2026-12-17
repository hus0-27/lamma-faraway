'use client';
import { useState } from 'react';

export function CopyInvite({ code }: { code: string }) {
  const [done, setDone] = useState(false);
  const copy = async () => {
    try { await navigator.clipboard.writeText(location.href); setDone(true); setTimeout(() => setDone(false), 1800); } catch {}
  };
  return (
    <button type="button" onClick={copy} disabled={!code} className="press btn-amber mt-auto inline-flex h-12 w-fit items-center rounded-full px-6 text-[15px] font-semibold disabled:opacity-40">
      {done ? 'Copied' : 'Copy the invite'}
    </button>
  );
}
