import { formatPercent } from '@/lib/format';
import type { Change } from '@/types/prices';

/** A price change, red when the price rose (worse for a buyer) and green when it fell. */
export default function ChangeBadge({ change }: { change: Change | null }) {
    if (change === null) {
        return <span className="text-xs text-stone-400">–</span>;
    }

    if (change.to === change.from) {
        return <span className="rounded-md bg-stone-100 px-1.5 py-0.5 text-xs font-medium text-stone-500">Tetap</span>;
    }

    const rose = change.to > change.from;

    return (
        <span
            className={`rounded-md px-1.5 py-0.5 text-xs font-semibold tabular-nums ${
                rose ? 'bg-red-50 text-red-700' : 'bg-emerald-50 text-emerald-700'
            }`}
        >
            <span aria-hidden>{rose ? '▲' : '▼'}</span> <span className="sr-only">{rose ? 'Naik' : 'Turun'}</span>
            {formatPercent(change.pct)}
        </span>
    );
}
