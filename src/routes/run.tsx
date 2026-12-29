// src/routes/run.tsx

import { t } from "@wavyn/core/i18n";
import { House, MonitorPlay, PanelRight } from "lucide-react";
import { useEffect, useRef } from "react";
import { Link, useBlocker, useSearchParams } from "react-router";

import Tutorial from "@wavyn/core/components/Tutorial/Tutorial";
import { useToast } from "@wavyn/core/toast/ToastContext";

import AndroidPlayer from "@/components/Android/AndroidPlayer";
import { errorMessage } from "@/lib/format";
import { TUTORIALS } from "@/lib/tutorials";
import AndroidService from "@/services/AndroidService";
import { OVERLAY_PATH, PANEL_PATH } from "@/shared/Android";

/** Una aplicación de Android en la ventana de Wavyn. */
export default function RunPage() {
    const [params] = useSearchParams();
    const packageName = params.get("app") ?? "";
    const toast = useToast();

    // Volver al inicio, con el botón o hacia atrás, espera a que Android se apague: no se queda gastando memoria.
    const home = useBlocker(({ nextLocation }) => nextLocation.pathname === "/");
    const leavingRef = useRef(false);

    useEffect(() => {
        if (home.state !== "blocked" || leavingRef.current) return;
        leavingRef.current = true;

        void AndroidService.stop()
            .catch((error: unknown) => toast.error({ title: t("droid.android.cantStop"), message: errorMessage(error) }))
            .then(() => home.proceed());
    }, [home, toast]);

    async function copy(path: string, message: string) {
        try {
            await navigator.clipboard.writeText(`${window.location.origin}${path}`);
            toast.success({ title: t("droid.run.copied"), message });
        } catch (error) {
            toast.error({ title: t("droid.run.cantCopy"), message: errorMessage(error) });
        }
    }

    return (
        <main className="android-page">
            <AndroidPlayer
                key={packageName}
                package={packageName}
                autoStart
            >
                <Link
                    to="/"
                    className="panel-button"
                >
                    <House size={14} />
                    {t("droid.run.home")}
                </Link>

                <button
                    type="button"
                    className="panel-button"
                    data-tutorial="overlay"
                    title={t("droid.run.overlayTitle")}
                    onClick={() => void copy(OVERLAY_PATH, t("droid.run.overlayCopied"))}
                >
                    <MonitorPlay size={14} />
                    {t("droid.run.copyOverlay")}
                </button>

                <button
                    type="button"
                    className="panel-button"
                    data-tutorial="panel"
                    title={t("droid.run.panelTitle")}
                    onClick={() => void copy(PANEL_PATH, t("droid.run.panelCopied"))}
                >
                    <PanelRight size={14} />
                    {t("droid.run.copyPanel")}
                </button>

                <Tutorial tutorial={TUTORIALS.run} />
            </AndroidPlayer>
        </main>
    );
}
