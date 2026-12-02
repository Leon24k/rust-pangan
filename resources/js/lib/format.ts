const rupiah = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 0 });
const percent = new Intl.NumberFormat('id-ID', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const longDate = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric' });
const shortDate = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short' });

/** `64700` → `Rp 64.700`. */
export function formatRupiah(amount: number): string {
    return `Rp ${rupiah.format(amount)}`;
}

/** `2.345` → `2,3%`, without a sign. */
export function formatPercent(pct: number): string {
    return `${percent.format(Math.abs(pct))}%`;
}

/** `2026-12-02` → `2 Des 2026`. */
export function formatDate(date: string): string {
    return longDate.format(parseDate(date));
}

/** `2026-12-02` → `2 Des`. */
export function formatShortDate(date: string): string {
    return shortDate.format(parseDate(date));
}

/** The `YYYY-MM-DD` date `months` months before `date`. */
export function monthsBefore(date: string, months: number): string {
    const day = parseDate(date);
    day.setMonth(day.getMonth() - months);

    return [day.getFullYear(), day.getMonth() + 1, day.getDate()]
        .map((part) => String(part).padStart(2, '0'))
        .join('-');
}

// A bare `new Date('2026-12-02')` is UTC midnight, which shows as the day before west of UTC...
function parseDate(date: string): Date {
    const [year, month, day] = date.split('-').map(Number);

    return new Date(year, month - 1, day);
}
