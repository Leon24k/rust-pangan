import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import type { AlertRule } from '@/types/prices';

const WINDOWS = [1, 5, 20] as const;
const threshold = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2 });

/** A watched commodity's email alert rules as sentences, each editable in place. */
export default function AlertRules({ watchItemId, rules }: { watchItemId: number; rules: AlertRule[] }) {
    const [editing, setEditing] = useState<number | 'new' | null>(null);
    const action = `/pantauan/${watchItemId}/aturan`;
    const close = () => setEditing(null);

    return (
        <div className="flex flex-col gap-2 border-t border-stone-100 bg-stone-50/60 px-4 py-2.5 text-sm">
            {rules.length === 0 && editing !== 'new' && (
                <p className="text-xs text-stone-500">Belum ada peringatan email untuk bahan ini.</p>
            )}

            {rules.length > 0 && (
                <ul className="flex flex-col gap-1.5">
                    {rules.map((rule) => (
                        <li key={rule.id}>
                            {editing === rule.id ? (
                                <RuleForm action={`${action}/${rule.id}`} method="put" rule={rule} onClose={close} />
                            ) : (
                                <RuleSentence
                                    rule={rule}
                                    deleteHref={`${action}/${rule.id}`}
                                    onEdit={() => setEditing(rule.id)}
                                />
                            )}
                        </li>
                    ))}
                </ul>
            )}

            {editing === 'new' ? (
                <RuleForm action={action} method="post" onClose={close} />
            ) : (
                <button
                    type="button"
                    onClick={() => setEditing('new')}
                    className="self-start text-xs font-semibold text-emerald-700"
                >
                    + Tambah peringatan
                </button>
            )}
        </div>
    );
}

/** `Kabari saya jika naik ≥ 15% dalam 5 hari pasar`. */
function ruleSentence(rule: Pick<AlertRule, 'direction' | 'threshold_pct' | 'window_days'>): string {
    const verb = rule.direction === 'up' ? 'naik' : 'turun';

    return `Kabari saya jika ${verb} ≥ ${threshold.format(Number(rule.threshold_pct))}% dalam ${rule.window_days} hari pasar`;
}

function RuleSentence({ rule, deleteHref, onEdit }: { rule: AlertRule; deleteHref: string; onEdit: () => void }) {
    return (
        <div className="flex items-start justify-between gap-3">
            <p className="text-stone-700">
                <span aria-hidden>🔔 </span>
                {ruleSentence(rule)}
                {rule.state === 'triggered' && (
                    <span className="ml-1.5 rounded-md bg-amber-50 px-1.5 py-0.5 text-xs font-medium text-amber-800">
                        Sudah dikabari
                    </span>
                )}
            </p>
            <span className="flex shrink-0 gap-1 text-xs font-medium">
                <button
                    type="button"
                    onClick={onEdit}
                    className="rounded px-1.5 py-0.5 text-stone-600 hover:bg-stone-100"
                >
                    Ubah
                </button>
                <Link
                    href={deleteHref}
                    method="delete"
                    as="button"
                    preserveScroll
                    className="rounded px-1.5 py-0.5 text-red-700 hover:bg-red-50"
                >
                    Hapus
                </Link>
            </span>
        </div>
    );
}

interface RuleFormProps {
    action: string;
    method: 'post' | 'put';
    rule?: AlertRule;
    onClose: () => void;
}

function RuleForm({ action, method, rule, onClose }: RuleFormProps) {
    const field =
        'rounded-md border border-stone-300 bg-white px-2 py-1 text-sm focus:border-emerald-600 focus:outline-none';

    return (
        <Form
            action={action}
            method={method}
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            className="flex flex-col gap-2 rounded-lg border border-stone-200 bg-white p-3"
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-wrap items-center gap-x-1.5 gap-y-2 text-stone-700">
                        <span>Kabari saya jika</span>
                        <select
                            name="direction"
                            aria-label="Arah harga"
                            defaultValue={rule?.direction ?? 'up'}
                            className={field}
                        >
                            <option value="up">naik</option>
                            <option value="down">turun</option>
                        </select>
                        <span>≥</span>
                        <input
                            name="threshold_pct"
                            type="number"
                            inputMode="decimal"
                            min={1}
                            max={300}
                            step="any"
                            aria-label="Batas persentase"
                            defaultValue={rule ? Number(rule.threshold_pct) : 15}
                            className={`${field} w-20 tabular-nums`}
                        />
                        <span>% dalam</span>
                        <select
                            name="window_days"
                            aria-label="Jangka waktu"
                            defaultValue={rule?.window_days ?? 5}
                            className={field}
                        >
                            {WINDOWS.map((days) => (
                                <option key={days} value={days}>
                                    {days}
                                </option>
                            ))}
                        </select>
                        <span>hari pasar</span>
                    </div>

                    {[errors.direction, errors.threshold_pct, errors.window_days].filter(Boolean).map((error) => (
                        <p key={error} className="text-xs text-red-700">
                            {error}
                        </p>
                    ))}

                    <div className="flex gap-2">
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-emerald-700 px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-60"
                        >
                            Simpan
                        </button>
                        <button
                            type="button"
                            onClick={onClose}
                            className="rounded-md px-3 py-1.5 text-xs font-medium text-stone-600 hover:bg-stone-100"
                        >
                            Batal
                        </button>
                    </div>
                </>
            )}
        </Form>
    );
}
