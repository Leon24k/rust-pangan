import { Head, Link, router, usePage } from '@inertiajs/react';

import AppLayout from '@/layouts/AppLayout';

interface EmailSettings {
    email_alerts: boolean;
    weekly_digest: boolean;
}

interface TelegramSettings {
    linked: boolean;
    alerts: boolean;
}

interface Props extends EmailSettings {
    telegram: TelegramSettings | null;
}

export default function Edit({ email_alerts, weekly_digest, telegram }: Props) {
    const settings: EmailSettings = { email_alerts, weekly_digest };
    const save = (change: Partial<EmailSettings>) =>
        router.put('/pengaturan', { ...settings, ...change }, { preserveScroll: true });

    return (
        <AppLayout>
            <Head title="Pengaturan" />

            <header className="flex flex-col gap-1 px-4 pt-6 pb-4">
                <h1 className="text-xl font-bold">Pengaturan</h1>
                <p className="text-sm text-stone-500">Pilih pesan apa saja yang ingin Anda terima.</p>
            </header>

            <main className="flex flex-col gap-3 px-4 pb-6">
                <h2 className="text-sm font-semibold text-stone-500">Email</h2>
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

                {telegram && <Telegram settings={telegram} />}
            </main>
        </AppLayout>
    );
}

function Telegram({ settings }: { settings: TelegramSettings }) {
    const { flash } = usePage();
    const startLink = typeof flash.telegram_link === 'string' ? flash.telegram_link : null;

    return (
        <section className="flex flex-col gap-3 pt-3">
            <h2 className="text-sm font-semibold text-stone-500">Telegram</h2>

            {settings.linked ? (
                <>
                    <Toggle
                        label="Pesan Telegram"
                        description="Peringatan harga dan ringkasan mingguan di chat Telegram Anda, terpisah dari email."
                        checked={settings.alerts}
                        onChange={(telegram_alerts) =>
                            router.put('/pengaturan/telegram', { telegram_alerts }, { preserveScroll: true })
                        }
                    />
                    <div className="flex items-center justify-between gap-4 rounded-xl border border-stone-200 bg-white p-4">
                        <span className="text-sm text-stone-600">Chat Telegram sudah terhubung.</span>
                        <Link
                            href="/pengaturan/telegram"
                            method="delete"
                            as="button"
                            preserveScroll
                            className="shrink-0 text-sm font-semibold text-red-700"
                        >
                            Putuskan
                        </Link>
                    </div>
                </>
            ) : (
                <div className="flex flex-col items-start gap-3 rounded-xl border border-stone-200 bg-white p-4">
                    <p className="text-sm text-stone-600">
                        Terima peringatan harga dan ringkasan mingguan di Telegram, selain atau tanpa email.
                    </p>
                    {startLink ? (
                        <>
                            <a
                                href={startLink}
                                target="_blank"
                                rel="noopener noreferrer"
                                className="rounded-lg bg-sky-600 px-4 py-2.5 font-semibold text-white"
                            >
                                Buka Telegram
                            </a>
                            <p className="text-xs text-stone-500">
                                Tekan Start di chat bot. Tautan ini hanya untuk Anda, sekali pakai, dan berlaku 15
                                menit. Muat ulang halaman ini setelah terhubung.
                            </p>
                        </>
                    ) : (
                        <Link
                            href="/pengaturan/telegram"
                            method="post"
                            as="button"
                            preserveScroll
                            className="rounded-lg bg-sky-600 px-4 py-2.5 font-semibold text-white"
                        >
                            Hubungkan Telegram
                        </Link>
                    )}
                </div>
            )}
        </section>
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
