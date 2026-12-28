// src/components/ui/ProgressBar.tsx

/** Una barra de progreso. `value` va de 0 a 1; sin él, no se sabe cuánto falta. */
export default function ProgressBar({ label, value }: Readonly<{ label: string; value?: number }>) {
    const percent = value === undefined ? undefined : Math.min(100, Math.max(0, value * 100));

    return (
        <div
            className={`progress-bar ${percent === undefined ? "progress-bar--unknown" : ""}`}
            role="progressbar"
            aria-label={label}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent === undefined ? undefined : Math.round(percent)}
        >
            <div style={{ width: `${percent ?? 100}%` }} />
        </div>
    );
}
