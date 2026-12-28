// src/hooks/useDownloads.ts

import { useCallback, useEffect, useRef, useState } from "react";

import { useToast } from "@wavyn/core/toast/ToastContext";

import { errorMessage } from "@/lib/format";
import CatalogService from "@/services/CatalogService";
import { type AppDownload, isFinished } from "@/shared/Catalog";

const ACTIVE_MS = 700;
/** Las automáticas empiezan solas: se mira de vez en cuando si hay alguna. */
const IDLE_MS = 15_000;

/** Las descargas del catálogo. `onFinished`: ha terminado alguna (la biblioteca ha cambiado). */
export default function useDownloads(onFinished: () => void) {
    const toast = useToast();

    const [downloads, setDownloads] = useState<AppDownload[]>([]);

    const callback = useRef(onFinished);
    const active = useRef(new Set<string>());

    useEffect(() => {
        callback.current = onFinished;
    }, [onFinished]);

    const refresh = useCallback(async () => {
        try {
            const list = await CatalogService.downloads();
            const now = new Set(list.filter(download => !isFinished(download)).map(download => download.package));
            const ended = [...active.current].some(packageName => !now.has(packageName));

            active.current = now;
            setDownloads(list);

            if (ended) callback.current();
        } catch (error) {
            console.warn("[Descargas] No se pudieron leer:", error);
        }
    }, []);

    const busy = downloads.some(download => !isFinished(download));

    useEffect(() => {
        void refresh();

        // Con la ventana oculta no se consulta: no gasta nada mientras se emite.
        const interval = window.setInterval(
            () => {
                if (!document.hidden) void refresh();
            },
            busy ? ACTIVE_MS : IDLE_MS
        );

        return () => window.clearInterval(interval);
    }, [busy, refresh]);

    const run = useCallback(
        async (title: string, action: () => Promise<unknown>) => {
            try {
                await action();
            } catch (error) {
                toast.error({ title, message: errorMessage(error) });
            } finally {
                await refresh();
            }
        },
        [refresh, toast]
    );

    const start = useCallback(
        (packageName: string) => run("No se pudo descargar", () => CatalogService.download(packageName)),
        [run]
    );
    const cancel = useCallback(
        (packageName: string) => run("No se pudo cancelar", () => CatalogService.cancel(packageName)),
        [run]
    );

    return { downloads, refresh, start, cancel };
}
