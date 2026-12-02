import { Form, Link } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import AuthLayout from '@/layouts/AuthLayout';

export default function VerifyEmail({ email }: { email: string }) {
    return (
        <AuthLayout
            title="Cek email Anda"
            description={`Kami mengirim tautan verifikasi ke ${email}. Buka tautan itu untuk mulai memantau harga.`}
            footer={
                <Link href="/logout" method="post" as="button" className="font-medium text-stone-600">
                    Keluar
                </Link>
            }
        >
            <Form action="/verify-email" method="post" className="flex flex-col gap-2">
                {({ processing }) => (
                    <>
                        <p className="text-sm text-stone-500">Tidak menerima email? Cek folder spam, atau:</p>
                        <SubmitButton processing={processing}>Kirim ulang tautan</SubmitButton>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
