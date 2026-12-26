'use client';
import { useState } from 'react';

/**
 * Takes a page of this site somewhere else. On a phone it opens the phone's own share menu; on a computer, or if there is
 * no share menu, it copies the link. Where neither is allowed (some chat apps' browsers), it shows the link to copy by hand.
 */
export function SendLink({ label, phone, path, disabled, quiet }: { label: string; phone: boolean; path?: string; disabled?: boolean; quiet?: boolean }) {
  const [copied, setCopied] = useState(false);
  const [shown, setShown] = useState('');
  const send = async () => {
    const url = path ? location.origin + path : location.href;
    if (phone && navigator.share) {
      try { return await navigator.share({ title: document.title, url }); }
      catch (e) { if ((e as DOMException).name === 'AbortError') return; } // they closed the menu
    }
    try { await navigator.clipboard.writeText(url); setCopied(true); setTimeout(() => setCopied(false), 1800); }
    catch { setShown(url); }
  };
  return (
    <>
      <button type="button" onClick={send} disabled={disabled} className={`press ${quiet ? 'btn-ghost' : 'btn-amber mt-auto'} inline-flex h-12 w-fit items-center rounded-full px-6 text-[15px] font-semibold disabled:opacity-40`}>
        <span aria-live="polite">{copied ? 'Link copied' : label}</span>
      </button>
      {shown && (
        <label className="block w-full text-left text-[14px] text-mist">
          {phone ? 'Press and hold to copy the link' : 'Copy the link from here'}
          <input readOnly autoFocus value={shown} onFocus={(e) => e.currentTarget.setSelectionRange(0, shown.length, 'backward')} className="mt-2 h-12 w-full rounded-xl bg-white/6 px-4 font-mono text-[16px] text-cream ring-1 ring-white/12" />
        </label>
      )}
    </>
  );
}
