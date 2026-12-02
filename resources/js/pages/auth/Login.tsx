import { Form, Link } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import TextField from '@/components/TextField';
import AuthLayout from '@/layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout
            title="Masuk"
            description="Masuk untuk memantau harga bahan yang Anda beli."
            footer={
                <>
                    Belum punya akun?{' '}
                    <Link href="/register" className="font-medium text-emerald-700">
                        Daftar
                    </Link>
                </>
            }
        >
            <Form action="/login" method="post" resetOnError={['password']} className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField
                            name="email"
                            type="email"
                            label="Email"
                            placeholder="nama@contoh.com"
                            autoComplete="email"
                            autoFocus
                            required
                            error={errors.email}
                        />

                        <div className="flex flex-col gap-1">
                            <TextField
                                name="password"
                                type="password"
                                label="Kata sandi"
                                autoComplete="current-password"
                                required
                                error={errors.password}
                            />
                            <Link href="/forgot-password" className="self-end text-sm text-emerald-700">
                                Lupa kata sandi?
                            </Link>
                        </div>

                        <label className="flex items-center gap-2 text-sm">
                            <input type="checkbox" name="remember" value="1" className="size-4 accent-emerald-700" />
                            Ingat saya di perangkat ini
                        </label>

                        <SubmitButton processing={processing}>Masuk</SubmitButton>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
