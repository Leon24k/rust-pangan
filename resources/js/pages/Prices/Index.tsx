import { Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';

import ChangeBadge from '@/components/ChangeBadge';
import CityPicker from '@/components/CityPicker';
import SourceNote from '@/components/SourceNote';
import WatchButton from '@/components/WatchButton';
import AppLayout from '@/layouts/AppLayout';
import { formatDate, formatRupiah } from '@/lib/format';
import type { Change, Commodity, Region, WatchItem } from '@/types/prices';

interface CommodityPrice {
    commodity: Commodity;
    latest: { date: string; price_rupiah: number } | null;
    weekly_change: Change | null;
}

interface Props {
    region: Region;
    regions: Region[];
    prices: CommodityPrice[];
    latest_date: string | null;
    watched: WatchItem[];
}

type Sort = 'category' | 'rise';

export default function Index({ region, regions, prices, latest_date, watched }: Props) {
    const [sort, setSort] = useState<Sort>('category');
    const watchedByCommodity = new Map(watched.map((item) => [item.commodity_id, item]));

    function chooseCity(city: Region) {
        router.get('/', { region: city.id });
    }

    return (
        <AppLayout>
            <Head title={`Harga pangan di ${region.name}`} />

            <header className="flex flex-col gap-3 px-4 pt-6 pb-4">
                <div>
                    <h1 className="text-xl font-bold">Harga pangan terbaru</h1>
                    <p className="text-sm text-stone-500">Harga terakhir dan perubahan 5 hari pasar terakhir.</p>
                </div>

                <CityPicker regions={regions} selected={region} onSelect={chooseCity} />

                <div role="group" aria-label="Urutkan" className="flex gap-2 text-sm">
                    <SortButton active={sort === 'category'} onClick={() => setSort('category')}>
                        Per kategori
                    </SortButton>
                    <SortButton active={sort === 'rise'} onClick={() => setSort('rise')}>
                        Naik paling tinggi
                    </SortButton>
                </div>
            </header>

            <main className="flex flex-1 flex-col gap-4 px-4">
                {sort === 'category' ? (
                    byCategory(prices).map(([category, items]) => (
                        <section key={category} className="flex flex-col gap-1.5">
                            <h2 className="px-1 text-xs font-semibold tracking-wide text-stone-500 uppercase">
                                {category}
                            </h2>
                            <PriceList region={region} items={items} watched={watchedByCommodity} />
                        </section>
                    ))
                ) : (
                    <PriceList region={region} items={byRise(prices)} watched={watchedByCommodity} />
                )}
            </main>

            <SourceNote latestDate={latest_date} />
        </AppLayout>
    );
}

function SortButton({ active, onClick, children }: { active: boolean; onClick: () => void; children: string }) {
    return (
        <button
            type="button"
            aria-pressed={active}
            onClick={onClick}
            className={`rounded-full border px-3 py-1.5 font-medium ${
                active ? 'border-stone-900 bg-stone-900 text-white' : 'border-stone-300 bg-white text-stone-700'
            }`}
        >
            {children}
        </button>
    );
}

interface PriceListProps {
    region: Region;
    items: CommodityPrice[];
    watched: Map<number, WatchItem>;
}

function PriceList({ region, items, watched }: PriceListProps) {
    return (
        <ul className="divide-y divide-stone-100 overflow-hidden rounded-xl border border-stone-200 bg-white">
            {items.map((item) => (
                <li key={item.commodity.id}>
                    <PriceRow region={region} item={item} watchItem={watched.get(item.commodity.id) ?? null} />
                </li>
            ))}
        </ul>
    );
}

interface PriceRowProps {
    region: Region;
    item: CommodityPrice;
    watchItem: WatchItem | null;
}

function PriceRow({ region, item: { commodity, latest, weekly_change }, watchItem }: PriceRowProps) {
    if (latest === null) {
        return (
            <div className="flex items-center justify-between gap-3 px-4 py-3">
                <span className="text-stone-500">{commodity.name}</span>
                <span className="text-right text-xs text-stone-400">Tidak tersedia di kota ini</span>
            </div>
        );
    }

    return (
        <div className="flex items-center gap-3 px-4 py-3">
            <Link
                href={`/regions/${region.id}/commodities/${commodity.id}`}
                prefetch
                className="flex min-w-0 flex-1 items-center justify-between gap-3 active:bg-stone-50"
            >
                <span className="flex min-w-0 flex-col">
                    <span className="font-medium">{commodity.name}</span>
                    <span className="text-xs text-stone-500">{formatDate(latest.date)}</span>
                </span>
                <span className="flex shrink-0 flex-col items-end gap-1">
                    <span className="font-semibold tabular-nums">
                        {formatRupiah(latest.price_rupiah)}
                        <span className="text-xs font-normal text-stone-500">/{commodity.unit}</span>
                    </span>
                    <ChangeBadge change={weekly_change} />
                </span>
            </Link>
            <WatchButton regionId={region.id} commodityId={commodity.id} watchItem={watchItem} />
        </div>
    );
}

function byCategory(prices: CommodityPrice[]): [string, CommodityPrice[]][] {
    const groups = new Map<string, CommodityPrice[]>();

    for (const item of prices) {
        const category = item.commodity.category_name;
        groups.set(category, [...(groups.get(category) ?? []), item]);
    }

    return [...groups];
}

/** Biggest weekly rise first, then prices without a weekly change, then commodities this city doesn't report. */
function byRise(prices: CommodityPrice[]): CommodityPrice[] {
    const tier = (item: CommodityPrice) => (item.latest === null ? 2 : item.weekly_change === null ? 1 : 0);
    const pct = (item: CommodityPrice) => item.weekly_change?.pct ?? 0;

    return [...prices].sort((a, b) => tier(a) - tier(b) || pct(b) - pct(a));
}
