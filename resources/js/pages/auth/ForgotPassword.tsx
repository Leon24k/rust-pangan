import { Form, Link } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import TextField from '@/components/TextField';
import AuthLayout from '@/layouts/AuthLayout';

export default function ForgotPassword() {
    return (
        <AuthLayout
            title="Lupa kata sandi"
            description="Masukkan email akun Anda. Kami akan mengirim tautan untuk membuat kata sandi baru."
            footer={
                <>
                    Ingat kata sandinya?{' '}
                    <Link href="/login" className="font-medium text-emerald-700">
                        Masuk
                    </Link>
                </>
            }
        >
            <Form action="/forgot-password" method="post" className="flex flex-col gap-4">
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

                        <SubmitButton processing={processing}>Kirim tautan</SubmitButton>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
