import { useEffect, useMemo, useRef, useState } from 'react';

import type { Region } from '@/types/prices';

interface Props {
    regions: Region[];
    selected: Region;
    onSelect: (region: Region) => void;
}

/** A button naming the current city that opens a searchable list of cities grouped by province. */
export default function CityPicker({ regions, selected, onSelect }: Props) {
    const [open, setOpen] = useState(false);
    const [search, setSearch] = useState('');
    const input = useRef<HTMLInputElement>(null);

    const provinces = useMemo(() => groupByProvince(regions, search), [regions, search]);

    useEffect(() => {
        if (open) input.current?.focus();
    }, [open]);

    function choose(region: Region) {
        setOpen(false);
        setSearch('');
        if (region.id !== selected.id) onSelect(region);
    }

    return (
        <>
            <button
                type="button"
                onClick={() => setOpen(true)}
                className="flex w-full items-center justify-between gap-3 rounded-xl border border-stone-200 bg-white px-4 py-3 text-left shadow-sm active:bg-stone-50"
            >
                <span className="flex min-w-0 flex-col">
                    <span className="truncate font-semibold text-stone-900">{selected.name}</span>
                    <span className="truncate text-xs text-stone-500">{selected.province_name}</span>
                </span>
                <span className="shrink-0 text-sm font-medium text-emerald-700">Ganti kota</span>
            </button>

            {open && (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-label="Pilih kota"
                    className="fixed inset-0 z-50 flex flex-col bg-white"
                >
                    <div className="flex items-center gap-2 border-b border-stone-200 p-3">
                        <input
                            ref={input}
                            type="search"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            onKeyDown={(event) => event.key === 'Escape' && setOpen(false)}
                            placeholder="Cari kota atau provinsi"
                            className="min-w-0 flex-1 rounded-lg border border-stone-300 px-3 py-2 text-base outline-none focus:border-emerald-600"
                        />
                        <button
                            type="button"
                            onClick={() => setOpen(false)}
                            className="px-2 py-2 text-sm font-medium text-stone-600"
                        >
                            Tutup
                        </button>
                    </div>

                    <div className="flex-1 overflow-y-auto pb-8">
                        {provinces.length === 0 && (
                            <p className="p-6 text-center text-sm text-stone-500">Kota tidak ditemukan.</p>
                        )}
                        {provinces.map(([province, cities]) => (
                            <section key={province}>
                                <h2 className="sticky top-0 bg-stone-100 px-4 py-1.5 text-xs font-semibold tracking-wide text-stone-500 uppercase">
                                    {province}
                                </h2>
                                <ul>
                                    {cities.map((region) => (
                                        <li key={region.id}>
                                            <button
                                                type="button"
                                                onClick={() => choose(region)}
                                                className={`w-full border-b border-stone-100 px-4 py-3 text-left active:bg-stone-50 ${
                                                    region.id === selected.id
                                                        ? 'font-semibold text-emerald-700'
                                                        : 'text-stone-800'
                                                }`}
                                            >
                                                {region.name}
                                            </button>
                                        </li>
                                    ))}
                                </ul>
                            </section>
                        ))}
                    </div>
                </div>
            )}
        </>
    );
}

function groupByProvince(regions: Region[], search: string): [string, Region[]][] {
    const query = search.trim().toLowerCase();
    const groups = new Map<string, Region[]>();

    for (const region of regions) {
        const matches =
            query === '' ||
            region.name.toLowerCase().includes(query) ||
            region.province_name.toLowerCase().includes(query);

        if (matches) groups.set(region.province_name, [...(groups.get(region.province_name) ?? []), region]);
    }

    return [...groups];
}
