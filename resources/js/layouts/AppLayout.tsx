import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

/** The mobile-width page shell with the site header, shared by every page outside the auth forms. */
export default function AppLayout({ children }: { children: ReactNode }) {
    return (
        <div className="mx-auto flex min-h-screen max-w-xl flex-col bg-stone-50 text-stone-900">
            <SiteHeader />
            {children}
        </div>
    );
}

function SiteHeader() {
    const { auth, status } = usePage().props;

    return (
        <>
            <nav className="flex items-center justify-between gap-3 border-b border-stone-200 px-4 py-3 text-sm">
                <Link href="/" className="font-bold text-emerald-800">
                    Harga Pangan
                </Link>

                {auth.user ? (
                    <div className="flex items-center gap-3">
                        <Link href="/pantauan" className="font-medium text-stone-700">
                            Pantauan saya
                        </Link>
                        <UserMenu name={auth.user.name} email={auth.user.email} />
                    </div>
                ) : (
                    <div className="flex items-center gap-2">
                        <Link href="/login" className="px-2 py-1 font-medium text-stone-700">
                            Masuk
                        </Link>
                        <Link href="/register" className="rounded-full bg-stone-900 px-3 py-1.5 font-medium text-white">
                            Daftar
                        </Link>
                    </div>
                )}
            </nav>

            {status && (
                <p role="status" className="mx-4 mt-3 rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-800">
                    {status}
                </p>
            )}
        </>
    );
}

function UserMenu({ name, email }: { name: string; email: string }) {
    return (
        <details className="relative">
            <summary
                aria-label="Menu akun"
                className="flex size-8 cursor-pointer list-none items-center justify-center rounded-full bg-emerald-100 font-semibold text-emerald-800"
            >
                {name.charAt(0).toUpperCase()}
            </summary>
            <div className="absolute right-0 z-10 mt-2 w-56 rounded-xl border border-stone-200 bg-white p-1 shadow-lg">
                <div className="px-3 py-2">
                    <p className="truncate font-medium">{name}</p>
                    <p className="truncate text-xs text-stone-500">{email}</p>
                </div>
                <Link href="/pengaturan" className="block w-full rounded-lg px-3 py-2 font-medium hover:bg-stone-50">
                    Pengaturan
                </Link>
                <Link
                    href="/logout"
                    method="post"
                    as="button"
                    className="w-full rounded-lg px-3 py-2 text-left font-medium text-red-700 hover:bg-red-50"
                >
                    Keluar
                </Link>
            </div>
        </details>
    );
}
