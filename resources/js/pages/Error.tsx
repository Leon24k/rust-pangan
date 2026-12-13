import { Head, Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const MESSAGES: Record<number, string> = {
    403: 'Tautan ini tidak valid lagi, atau Anda tidak punya akses ke halaman ini.',
    404: 'Halaman ini tidak ditemukan.',
    419: 'Halaman ini sudah kedaluwarsa. Muat ulang, lalu coba lagi.',
    429: 'Terlalu banyak percobaan. Tunggu sebentar, lalu coba lagi.',
    503: 'Situs sedang dalam perbaikan. Coba lagi sebentar lagi.',
};

export default function Error({ error }: Props) {
    const message = MESSAGES[error.status] ?? 'Terjadi kesalahan di sisi kami. Coba lagi sebentar lagi.';

    return (
        <div className="flex min-h-screen flex-col items-center justify-center gap-4 bg-stone-50 px-6 text-center text-stone-900">
            <Head title={`Galat ${error.status}`} />

            <main className="flex flex-col items-center gap-2">
                <p className="text-sm font-semibold text-stone-500">{error.status}</p>
                <h1 className="text-lg font-bold">{message}</h1>
            </main>

            <Link href="/" className="rounded-full bg-emerald-700 px-4 py-2 text-sm font-semibold text-white">
                Lihat harga pangan
            </Link>
        </div>
    );
}
