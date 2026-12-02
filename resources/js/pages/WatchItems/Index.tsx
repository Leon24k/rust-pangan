import { Head, Link, usePage } from '@inertiajs/react';

import AlertRules from '@/components/AlertRules';
import ChangeBadge from '@/components/ChangeBadge';
import SourceNote from '@/components/SourceNote';
import AppLayout from '@/layouts/AppLayout';
import { formatDate, formatRupiah } from '@/lib/format';
import type { AlertRule, Change, Commodity, Region } from '@/types/prices';

interface WatchedPrice {
    id: number;
    region: Region;
    commodity: Commodity;
    latest: { date: string; price_rupiah: number } | null;
    weekly_change: Change | null;
    alert_rules: AlertRule[];
}

export default function Index({ watch_items }: { watch_items: WatchedPrice[] }) {
    const { auth } = usePage().props;
    const latestDate = watch_items.reduce<string | null>(
        (latest, item) => (item.latest && (!latest || item.latest.date > latest) ? item.latest.date : latest),
        null,
    );

    return (
        <AppLayout>
            <Head title="Pantauan saya" />

            <header className="flex flex-col gap-1 px-4 pt-6 pb-4">
                <h1 className="text-xl font-bold">Pantauan saya</h1>
                <p className="text-sm text-stone-500">
                    Harga terakhir dan perubahan 5 hari pasar terakhir. Kami kirim email saat harga bergerak melewati
                    batas Anda.
                </p>
                {auth.user && !auth.user.email_alerts && (
                    <p className="mt-2 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900">
                        Email peringatan sedang mati.{' '}
                        <Link href="/pengaturan" className="font-semibold underline">
                            Nyalakan di Pengaturan
                        </Link>
                    </p>
                )}
            </header>

            <main className="flex flex-1 flex-col gap-4 px-4">
                {watch_items.length === 0 ? (
                    <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-stone-300 bg-white p-5">
                        <p className="text-sm text-stone-600">
                            Belum ada bahan yang Anda pantau. Buka papan harga, lalu ketuk <strong>+ Pantau</strong>{' '}
                            pada bahan yang sering Anda beli.
                        </p>
                        <Link href="/" className="rounded-full bg-stone-900 px-4 py-2 text-sm font-medium text-white">
                            Lihat papan harga
                        </Link>
                    </div>
                ) : (
                    byCity(watch_items).map(([city, items]) => (
                        <section key={city} className="flex flex-col gap-1.5">
                            <h2 className="px-1 text-xs font-semibold tracking-wide text-stone-500 uppercase">
                                {city}
                            </h2>
                            <ul className="divide-y divide-stone-100 overflow-hidden rounded-xl border border-stone-200 bg-white">
                                {items.map((item) => (
                                    <li key={item.id}>
                                        <WatchedRow item={item} />
                                        <AlertRules watchItemId={item.id} rules={item.alert_rules} />
                                    </li>
                                ))}
                            </ul>
                        </section>
                    ))
                )}
            </main>

            <SourceNote latestDate={latestDate} />
        </AppLayout>
    );
}

function WatchedRow({ item: { id, region, commodity, latest, weekly_change } }: { item: WatchedPrice }) {
    return (
        <div className="flex items-center gap-3 px-4 py-3">
            <Link
                href={`/regions/${region.id}/commodities/${commodity.id}`}
                prefetch
                className="flex min-w-0 flex-1 items-center justify-between gap-3"
            >
                <span className="flex min-w-0 flex-col">
                    <span className="font-medium">{commodity.name}</span>
                    <span className="text-xs text-stone-500">
                        {latest ? formatDate(latest.date) : 'Belum ada harga di kota ini'}
                    </span>
                </span>
                {latest && (
                    <span className="flex shrink-0 flex-col items-end gap-1">
                        <span className="font-semibold tabular-nums">
                            {formatRupiah(latest.price_rupiah)}
                            <span className="text-xs font-normal text-stone-500">/{commodity.unit}</span>
                        </span>
                        <ChangeBadge change={weekly_change} />
                    </span>
                )}
            </Link>
            <Link
                href={`/pantauan/${id}`}
                method="delete"
                as="button"
                preserveScroll
                aria-label={`Berhenti memantau ${commodity.name} di ${region.name}`}
                className="shrink-0 rounded-full px-2 py-1 text-lg leading-none text-stone-400 hover:bg-stone-100"
            >
                ×
            </Link>
        </div>
    );
}

function byCity(items: WatchedPrice[]): [string, WatchedPrice[]][] {
    const groups = new Map<string, WatchedPrice[]>();

    for (const item of items) {
        groups.set(item.region.name, [...(groups.get(item.region.name) ?? []), item]);
    }

    return [...groups];
}
