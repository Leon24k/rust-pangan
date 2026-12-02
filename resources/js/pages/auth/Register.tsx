import { Form, Link } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import TextField from '@/components/TextField';
import AuthLayout from '@/layouts/AuthLayout';

export default function Register() {
    return (
        <AuthLayout
            title="Daftar"
            description="Buat akun gratis untuk menyimpan daftar bahan yang ingin Anda pantau."
            footer={
                <>
                    Sudah punya akun?{' '}
                    <Link href="/login" className="font-medium text-emerald-700">
                        Masuk
                    </Link>
                </>
            }
        >
            <Form
                action="/register"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <TextField
                            name="name"
                            label="Nama"
                            placeholder="Nama Anda atau nama usaha"
                            autoComplete="name"
                            autoFocus
                            required
                            error={errors.name}
                        />
                        <TextField
                            name="email"
                            type="email"
                            label="Email"
                            placeholder="nama@contoh.com"
                            autoComplete="email"
                            required
                            error={errors.email}
                        />
                        <TextField
                            name="password"
                            type="password"
                            label="Kata sandi"
                            autoComplete="new-password"
                            minLength={8}
                            required
                            error={errors.password}
                        />
                        <TextField
                            name="password_confirmation"
                            type="password"
                            label="Ulangi kata sandi"
                            autoComplete="new-password"
                            required
                            error={errors.password_confirmation}
                        />

                        <SubmitButton processing={processing}>Buat akun</SubmitButton>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
