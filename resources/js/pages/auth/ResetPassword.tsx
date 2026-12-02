import { Form } from '@inertiajs/react';

import SubmitButton from '@/components/SubmitButton';
import TextField from '@/components/TextField';
import AuthLayout from '@/layouts/AuthLayout';

interface Props {
    token: string;
    email: string;
}

export default function ResetPassword({ token, email }: Props) {
    return (
        <AuthLayout title="Kata sandi baru" description="Buat kata sandi baru untuk akun Anda.">
            <Form
                action="/reset-password"
                method="post"
                transform={(data) => ({ ...data, token, email })}
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <TextField
                            name="email"
                            type="email"
                            label="Email"
                            defaultValue={email}
                            autoComplete="username"
                            readOnly
                            error={errors.email ?? errors.token}
                        />
                        <TextField
                            name="password"
                            type="password"
                            label="Kata sandi baru"
                            autoComplete="new-password"
                            minLength={8}
                            autoFocus
                            required
                            error={errors.password}
                        />
                        <TextField
                            name="password_confirmation"
                            type="password"
                            label="Ulangi kata sandi baru"
                            autoComplete="new-password"
                            required
                            error={errors.password_confirmation}
                        />

                        <SubmitButton processing={processing}>Simpan kata sandi</SubmitButton>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
