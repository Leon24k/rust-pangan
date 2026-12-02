import { Head, Link } from '@inertiajs/react';

import AppLayout from '@/layouts/AppLayout';

const LISTS = {
    peringatan: 'email peringatan harga',
    ringkasan: 'email ringkasan mingguan',
} as const;

export default function Show({ list }: { list: keyof typeof LISTS }) {
    return (
        <AppLayout>
            <Head title="Berhenti berlangganan" />

            <main className="flex flex-col items-start gap-3 px-4 py-8">
                <h1 className="text-xl font-bold">Anda sudah berhenti berlangganan</h1>
                <p className="text-sm text-stone-600">
                    Kami tidak akan mengirim {LISTS[list]} lagi. Anda bisa menyalakannya kembali kapan saja di
                    Pengaturan.
                </p>
                <Link href="/pengaturan" className="rounded-full bg-stone-900 px-4 py-2 text-sm font-medium text-white">
                    Buka Pengaturan
                </Link>
            </main>
        </AppLayout>
    );
}
