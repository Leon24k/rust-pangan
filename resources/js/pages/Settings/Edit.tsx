import { Head, router } from '@inertiajs/react';

import AppLayout from '@/layouts/AppLayout';

interface Settings {
    email_alerts: boolean;
    weekly_digest: boolean;
}

export default function Edit({ email_alerts, weekly_digest }: Settings) {
    const settings: Settings = { email_alerts, weekly_digest };
    const save = (change: Partial<Settings>) =>
        router.put('/pengaturan', { ...settings, ...change }, { preserveScroll: true });

    return (
        <AppLayout>
            <Head title="Pengaturan" />

            <header className="flex flex-col gap-1 px-4 pt-6 pb-4">
                <h1 className="text-xl font-bold">Pengaturan</h1>
                <p className="text-sm text-stone-500">Pilih email apa saja yang ingin Anda terima.</p>
            </header>

            <main className="flex flex-col gap-3 px-4 pb-6">
                <Toggle
                    label="Peringatan harga"
                    description="Email saat harga bahan yang Anda pantau bergerak melewati batas yang Anda atur."
                    checked={settings.email_alerts}
                    onChange={(email_alerts) => save({ email_alerts })}
                />
                <Toggle
                    label="Ringkasan mingguan"
                    description="Email setiap Sabtu pagi: bahan yang paling naik dan turun di kota Anda, dan bahan yang Anda pantau."
                    checked={settings.weekly_digest}
                    onChange={(weekly_digest) => save({ weekly_digest })}
                />
            </main>
        </AppLayout>
    );
}

interface ToggleProps {
    label: string;
    description: string;
    checked: boolean;
    onChange: (checked: boolean) => void;
}

function Toggle({ label, description, checked, onChange }: ToggleProps) {
    return (
        <label className="flex cursor-pointer items-start justify-between gap-4 rounded-xl border border-stone-200 bg-white p-4">
            <span className="flex flex-col gap-0.5">
                <span className="font-medium">{label}</span>
                <span className="text-sm text-stone-500">{description}</span>
            </span>
            <input
                type="checkbox"
                role="switch"
                checked={checked}
                onChange={(event) => onChange(event.target.checked)}
                className="mt-1 size-5 shrink-0 accent-emerald-700"
            />
        </label>
    );
}
