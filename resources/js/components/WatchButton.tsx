import { Link, usePage } from '@inertiajs/react';

import type { WatchItem } from '@/types/prices';

interface Props {
    regionId: number;
    commodityId: number;
    watchItem: WatchItem | null;
}

/** Adds or removes a commodity from the user's watchlist in place; a guest is sent to log in and brought back here. */
export default function WatchButton({ regionId, commodityId, watchItem }: Props) {
    const {
        props: { auth },
        url,
    } = usePage();
    const base = 'shrink-0 rounded-full border px-3 py-1.5 text-xs font-semibold';

    if (!auth.user) {
        return (
            <Link
                href={`/login?kembali=${encodeURIComponent(url)}`}
                className={`${base} border-stone-300 bg-white text-stone-700`}
            >
                + Pantau
            </Link>
        );
    }

    if (watchItem) {
        return (
            <Link
                href={`/pantauan/${watchItem.id}`}
                method="delete"
                as="button"
                preserveScroll
                aria-pressed
                className={`${base} border-emerald-700 bg-emerald-700 text-white`}
            >
                ✓ Dipantau
            </Link>
        );
    }

    return (
        <Link
            href="/pantauan"
            method="post"
            as="button"
            data={{ region_id: regionId, commodity_id: commodityId }}
            preserveScroll
            aria-pressed={false}
            className={`${base} border-stone-300 bg-white text-stone-700`}
        >
            + Pantau
        </Link>
    );
}
