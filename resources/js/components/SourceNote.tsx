import { formatDate } from '@/lib/format';

export default function SourceNote({ latestDate }: { latestDate: string | null }) {
    return (
        <footer className="flex flex-col gap-1 px-4 py-6 text-xs leading-relaxed text-stone-500">
            <p>
                Sumber: PIHPS Nasional, Bank Indonesia. Harga rata-rata eceran pasar tradisional, bisa berbeda dengan
                harga pemasok Anda.
            </p>
            <p>{latestDate ? `Data terakhir: ${formatDate(latestDate)}` : 'Belum ada data untuk kota ini.'}</p>
        </footer>
    );
}
