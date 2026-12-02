export default function SubmitButton({ processing, children }: { processing: boolean; children: string }) {
    return (
        <button
            type="submit"
            disabled={processing}
            className="rounded-lg bg-emerald-700 px-4 py-2.5 font-semibold text-white disabled:opacity-60"
        >
            {children}
        </button>
    );
}
