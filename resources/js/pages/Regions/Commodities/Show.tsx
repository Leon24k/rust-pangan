import { Head, Link } from '@inertiajs/react';
import { useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { CartesianGrid, Line, LineChart, Tooltip, XAxis, YAxis } from 'recharts';
import type { DotItemDotProps, TooltipContentProps } from 'recharts';

import ChangeBadge from '@/components/ChangeBadge';
import SourceNote from '@/components/SourceNote';
import WatchButton from '@/components/WatchButton';
import AppLayout from '@/layouts/AppLayout';
import { formatDate, formatRupiah, formatShortDate, monthsBefore } from '@/lib/format';
import type { Change, Commodity, Region, WatchItem } from '@/types/prices';

interface Point {
    date: string;
    price_rupiah: number | null;
}

type PricedPoint = Point & { price_rupiah: number };

interface Props {
    region: Region;
    commodity: Commodity;
    points: Point[];
    latest_date: string | null;
    weekly_change: Change | null;
    monthly_change: Change | null;
    watch_item: WatchItem | null;
}

const RANGES = [
    { label: '1B', months: 1 },
    { label: '3B', months: 3 },
    { label: '6B', months: 6 },
] as const;

export default function Show({
    region,
    commodity,
    points,
    latest_date,
    weekly_change,
    monthly_change,
    watch_item,
}: Props) {
    const [months, setMonths] = useState<number>(3);

    const shown = useMemo(() => {
        if (latest_date === null) return [];
        const cutoff = monthsBefore(latest_date, months);

        return points.filter((point) => point.date > cutoff);
    }, [points, latest_date, months]);

    const latest = points.findLast((point) => point.price_rupiah !== null);
    const priced = shown.filter((point): point is PricedPoint => point.price_rupiah !== null);
    const lowest = priced.reduce<PricedPoint | null>(
        (low, point) => (low && low.price_rupiah <= point.price_rupiah ? low : point),
        null,
    );
    const highest = priced.reduce<PricedPoint | null>(
        (high, point) => (high && high.price_rupiah >= point.price_rupiah ? high : point),
        null,
    );

    return (
        <AppLayout>
            <Head title={`${commodity.name} di ${region.name}`} />

            <header className="flex flex-col gap-1 px-4 pt-6 pb-4">
                <Link href={`/?region=${region.id}`} className="text-sm font-medium text-emerald-700">
                    ← {region.name}
                </Link>
                <div className="flex items-center justify-between gap-3">
                    <h1 className="text-xl font-bold">{commodity.name}</h1>
                    {(latest || watch_item) && (
                        <WatchButton regionId={region.id} commodityId={commodity.id} watchItem={watch_item} />
                    )}
                </div>
                {latest?.price_rupiah != null ? (
                    <p className="flex flex-wrap items-baseline gap-x-2">
                        <span className="text-3xl font-bold tabular-nums">{formatRupiah(latest.price_rupiah)}</span>
                        <span className="text-sm text-stone-500">
                            /{commodity.unit} · {formatDate(latest.date)}
                        </span>
                    </p>
                ) : (
                    <p className="text-sm text-stone-500">Tidak tersedia di kota ini.</p>
                )}
            </header>

            <main className="flex flex-1 flex-col gap-4 px-4">
                <section className="flex flex-col gap-3 rounded-xl border border-stone-200 bg-white p-3">
                    <div role="tablist" aria-label="Rentang waktu" className="flex gap-1 self-end text-sm">
                        {RANGES.map((range) => (
                            <button
                                key={range.label}
                                type="button"
                                role="tab"
                                aria-selected={months === range.months}
                                onClick={() => setMonths(range.months)}
                                className={`rounded-md px-3 py-1 font-medium ${
                                    months === range.months ? 'bg-stone-900 text-white' : 'text-stone-600'
                                }`}
                            >
                                {range.label}
                            </button>
                        ))}
                    </div>

                    {priced.length > 0 ? (
                        <PriceChart points={shown} />
                    ) : (
                        <p className="py-16 text-center text-sm text-stone-500">Belum ada harga pada rentang ini.</p>
                    )}
                </section>

                <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-xl border border-stone-200 bg-stone-200">
                    <Stat label="5 hari pasar">
                        <ChangeBadge change={weekly_change} />
                    </Stat>
                    <Stat label="20 hari pasar">
                        <ChangeBadge change={monthly_change} />
                    </Stat>
                    <Stat label="Terendah">
                        <PricedOn point={lowest} />
                    </Stat>
                    <Stat label="Tertinggi">
                        <PricedOn point={highest} />
                    </Stat>
                </dl>
            </main>

            <SourceNote latestDate={latest_date} />
        </AppLayout>
    );
}

/** The price line over trading days only, leaving gaps where the city reported no price. */
function PriceChart({ points }: { points: Point[] }) {
    return (
        <LineChart
            responsive
            data={points}
            style={{ width: '100%', height: 240 }}
            margin={{ top: 8, right: 8, left: 0, bottom: 0 }}
        >
            <CartesianGrid vertical={false} stroke="#e7e5e4" />
            <XAxis
                dataKey="date"
                tickFormatter={formatShortDate}
                minTickGap={24}
                tick={{ fontSize: 11, fill: '#78716c' }}
                tickLine={false}
                axisLine={false}
            />
            <YAxis
                domain={['auto', 'auto']}
                tickFormatter={(price: number) => `${(price / 1000).toLocaleString('id-ID')}rb`}
                width={44}
                tick={{ fontSize: 11, fill: '#78716c' }}
                tickLine={false}
                axisLine={false}
            />
            <Tooltip content={PriceTooltip} />
            <Line
                type="linear"
                dataKey="price_rupiah"
                stroke="#047857"
                strokeWidth={2}
                connectNulls={false}
                dot={(props: DotItemDotProps) => <IsolatedDot key={props.index} {...props} data={points} />}
                isAnimationActive={false}
            />
        </LineChart>
    );
}

// A price with no reported neighbor has no segment to draw, so it would vanish without a dot...
function IsolatedDot({ index, cx, cy, data }: DotItemDotProps & { data: Point[] }) {
    const isolated =
        data[index]?.price_rupiah != null &&
        data[index - 1]?.price_rupiah == null &&
        data[index + 1]?.price_rupiah == null;

    return isolated && cx != null && cy != null ? <circle cx={cx} cy={cy} r={3} fill="#047857" /> : null;
}

function PriceTooltip({ active, payload }: TooltipContentProps) {
    const point = payload?.[0]?.payload as Point | undefined;
    if (!active || !point) return null;

    return (
        <div className="rounded-lg border border-stone-200 bg-white px-3 py-2 text-xs shadow">
            <p className="text-stone-500">{formatDate(point.date)}</p>
            <p className="font-semibold tabular-nums">
                {point.price_rupiah === null ? 'Tidak ada laporan' : formatRupiah(point.price_rupiah)}
            </p>
        </div>
    );
}

function Stat({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div className="flex flex-col gap-1 bg-white px-4 py-3">
            <dt className="text-xs text-stone-500">{label}</dt>
            <dd>{children}</dd>
        </div>
    );
}

function PricedOn({ point }: { point: PricedPoint | null }) {
    if (point === null) return <span className="text-xs text-stone-400">–</span>;

    return (
        <span className="flex flex-col">
            <span className="font-semibold tabular-nums">{formatRupiah(point.price_rupiah)}</span>
            <span className="text-xs text-stone-500">{formatDate(point.date)}</span>
        </span>
    );
}
