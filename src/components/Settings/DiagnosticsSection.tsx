// src/components/Settings/DiagnosticsSection.tsx

import { t } from "@wavyn/core/i18n";
import { Copy, FileText } from "lucide-react";
import { useState } from "react";

import { apiRequest } from "@wavyn/core/lib/api";
import { useToast } from "@wavyn/core/toast/ToastContext";
import StableLabel from "@wavyn/core/components/ui/StableLabel";

/** El informe para enviar cuando algo falla (desktop/src/server/diagnostics.rs): se ve entero antes de copiarlo. */
export default function DiagnosticsSection() {
    const toast = useToast();

    const [report, setReport] = useState<string | null>(null);
    const [loading, setLoading] = useState(false);

    const fail = (error: unknown) =>
        toast.error({
            title: t("droid.diagnostics.failed"),
            message: error instanceof Error ? error.message : undefined
        });

    async function create() {
        setLoading(true);

        try {
            setReport((await apiRequest<{ report: string }>("/api/diagnostics")).report);
        } catch (error) {
            fail(error);
        } finally {
            setLoading(false);
        }
    }

    async function copy() {
        try {
            await navigator.clipboard.writeText(report ?? "");
            toast.success({ title: t("droid.diagnostics.copied") });
        } catch (error) {
            fail(error);
        }
    }

    return (
        <section className="home-section">
            <div className="home-section__header">
                <h2>{t("droid.diagnostics.title")}</h2>
                <p>{t("droid.diagnostics.description")}</p>
            </div>

            <div className="diagnostics">
                <div className="diagnostics__actions">
                    <button
                        type="button"
                        className="panel-button"
                        disabled={loading}
                        onClick={() => void create()}
                    >
                        <StableLabel
                            icon={<FileText size={14} />}
                            options={[t("droid.diagnostics.refresh"), t("droid.diagnostics.create")]}
                            current={report === null ? 1 : 0}
                        />
                    </button>

                    {report !== null && (
                        <button
                            type="button"
                            className="panel-button panel-button--primary"
                            onClick={() => void copy()}
                        >
                            <Copy size={14} />
                            {t("droid.diagnostics.copy")}
                        </button>
                    )}
                </div>

                {report !== null && (
                    <textarea
                        className="panel-input diagnostics__report"
                        readOnly
                        spellCheck={false}
                        rows={16}
                        aria-label={t("droid.diagnostics.title")}
                        value={report}
                    />
                )}
            </div>
        </section>
    );
}
