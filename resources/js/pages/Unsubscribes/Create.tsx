import { Form, Head } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import AppLayout from '@/layouts/AppLayout';

const QUESTIONS = {
    peringatan: 'Berhenti menerima peringatan harga?',
    ringkasan: 'Berhenti menerima ringkasan mingguan?',
} as const;

interface Props {
    list: keyof typeof QUESTIONS;
    action: string;
}

export default function Create({ list, action }: Props) {
    return (
        <AppLayout>
            <Head title="Berhenti berlangganan" />

            <main className="flex flex-col items-start gap-3 px-4 py-8">
                <h1 className="text-xl font-bold">{QUESTIONS[list]}</h1>
                <p className="text-sm text-stone-600">
                    Email ini tidak akan dikirim lagi. Anda bisa menyalakannya kembali kapan saja di Pengaturan.
                </p>
                <Form action={action} method="post">
                    {({ processing }) => <SubmitButton processing={processing}>Ya, berhenti</SubmitButton>}
                </Form>
            </main>
        </AppLayout>
    );
}
