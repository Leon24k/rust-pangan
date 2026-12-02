import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    description: string;
    footer?: ReactNode;
    children: ReactNode;
}

export default function AuthLayout({ title, description, footer, children }: Props) {
    const { status } = usePage().props;

    return (
        <div className="mx-auto flex min-h-screen max-w-xl flex-col gap-6 bg-stone-50 px-4 py-8 text-stone-900">
            <Head title={title} />

            <Link href="/" className="text-sm font-bold text-emerald-800">
                ← Harga Pangan
            </Link>

            <main className="flex flex-col gap-6 rounded-xl border border-stone-200 bg-white p-5">
                <div className="flex flex-col gap-1">
                    <h1 className="text-xl font-bold">{title}</h1>
                    <p className="text-sm text-stone-500">{description}</p>
                </div>

                {status && (
                    <p role="status" className="rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-800">
                        {status}
                    </p>
                )}

                {children}
            </main>

            {footer && <p className="text-center text-sm text-stone-600">{footer}</p>}
        </div>
    );
}
