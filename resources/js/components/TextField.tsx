import type { InputHTMLAttributes } from 'react';

interface Props extends InputHTMLAttributes<HTMLInputElement> {
    name: string;
    label: string;
    error?: string;
}

export default function TextField({ name, label, error, ...input }: Props) {
    return (
        <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">{label}</span>
            <input
                name={name}
                aria-invalid={error ? true : undefined}
                className={`rounded-lg border bg-white px-3 py-2.5 text-base ${
                    error ? 'border-red-400' : 'border-stone-300'
                } focus:border-emerald-600 focus:outline-none`}
                {...input}
            />
            {error && <span className="text-red-700">{error}</span>}
        </label>
    );
}
