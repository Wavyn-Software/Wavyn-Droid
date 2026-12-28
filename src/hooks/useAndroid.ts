// src/hooks/useAndroid.ts

import { useCallback, useEffect, useState } from "react";

import { useToast } from "@wavyn/core/toast/ToastContext";

import { errorMessage } from "@/lib/format";
import AndroidService from "@/services/AndroidService";
import type { AndroidCatalog, AndroidStatus } from "@/shared/Android";

const POLL_MS = 1000;

/** El estado de Android, al día mientras se ve la página, y las versiones que se pueden instalar. */
export default function useAndroid() {
    const toast = useToast();

    const [status, setStatus] = useState<AndroidStatus | null>(null);
    const [catalog, setCatalog] = useState<AndroidCatalog | null>(null);
    const [catalogError, setCatalogError] = useState<string | null>(null);

    const refresh = useCallback(async () => {
        try {
            setStatus(await AndroidService.status());
        } catch (error) {
            console.warn("[Android] No se pudo leer el estado:", error);
        }
    }, []);

    const loadCatalog = useCallback(async () => {
        setCatalogError(null);

        try {
            setCatalog(await AndroidService.catalog());
        } catch (error) {
            setCatalogError(errorMessage(error));
        }
    }, []);

    useEffect(() => {
        void refresh();

        // Con la ventana oculta no se consulta: no gasta nada mientras se emite.
        const interval = window.setInterval(() => {
            if (!document.hidden) void refresh();
        }, POLL_MS);

        return () => window.clearInterval(interval);
    }, [refresh]);

    // Al empezar y al terminar una instalación cambia lo que falta por descargar.
    const installStatus = status?.install.status;
    const installing = installStatus === "downloading" || installStatus === "unpacking";

    useEffect(() => {
        if (!installing) void loadCatalog();
    }, [installing, loadCatalog]);

    /** Hace una acción, avisa si falla y actualiza el estado. Devuelve si ha ido bien. */
    const run = useCallback(
        async (title: string, action: () => Promise<unknown>) => {
            try {
                await action();
                return true;
            } catch (error) {
                toast.error({ title, message: errorMessage(error) });
                return false;
            } finally {
                await refresh();
            }
        },
        [refresh, toast]
    );

    return { status, catalog, catalogError, installing, loadCatalog, run };
}
