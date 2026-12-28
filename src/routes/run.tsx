// src/routes/run.tsx

import { House, MonitorPlay, PanelRight } from "lucide-react";
import { Link, useSearchParams } from "react-router";

import { useToast } from "@wavyn/core/toast/ToastContext";

import AndroidPlayer from "@/components/Android/AndroidPlayer";
import { errorMessage } from "@/lib/format";
import { overlayPath, panelPath } from "@/shared/Android";

/** Una aplicación de Android en la ventana de Wavyn. */
export default function RunPage() {
    const [params] = useSearchParams();
    const packageName = params.get("app") ?? "";
    const toast = useToast();

    async function copy(path: string, message: string) {
        try {
            await navigator.clipboard.writeText(`${window.location.origin}${path}`);
            toast.success({ title: "Enlace copiado", message });
        } catch (error) {
            toast.error({ title: "No se pudo copiar", message: errorMessage(error) });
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
                    Inicio
                </Link>

                <button
                    type="button"
                    className="panel-button"
                    title="Solo la imagen, para una fuente de navegador de OBS"
                    onClick={() => void copy(overlayPath(packageName), "Pégalo en una fuente de navegador de OBS.")}
                >
                    <MonitorPlay size={14} />
                    Copiar overlay
                </button>

                <button
                    type="button"
                    className="panel-button"
                    title="Con los controles, para un panel de OBS"
                    onClick={() => void copy(panelPath(packageName), "Pégalo en Paneles > Paneles de navegador personalizados.")}
                >
                    <PanelRight size={14} />
                    Copiar panel
                </button>
            </AndroidPlayer>
        </main>
    );
}
