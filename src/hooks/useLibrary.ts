// src/hooks/useLibrary.ts

import { t } from "@wavyn/core/i18n";
import { useCallback, useEffect, useState } from "react";

import { useToast } from "@wavyn/core/toast/ToastContext";

import { errorMessage } from "@/lib/format";
import LibraryService from "@/services/LibraryService";
import type { ImportResult, ListedApp } from "@/shared/Library";

const OUTCOMES: Record<ImportResult["outcome"], () => string> = {
    imported: () => t("droid.library.imported"),
    updated: () => t("droid.library.updated"),
    already: () => t("droid.library.already")
};

/** La biblioteca de aplicaciones y añadirle archivos. */
export default function useLibrary() {
    const toast = useToast();

    const [apps, setApps] = useState<ListedApp[] | null>(null);
    const [error, setError] = useState<string | null>(null);
    /** El archivo que se está añadiendo y cuánto se ha enviado (de 0 a 1). */
    const [importing, setImporting] = useState<{ name: string; progress: number } | null>(null);

    const reload = useCallback(async () => {
        try {
            setApps(await LibraryService.list());
            setError(null);
        } catch (loadError) {
            setError(errorMessage(loadError));
        }
    }, []);

    useEffect(() => {
        const onChange = () => void reload();

        onChange();
        // La ventana avisa al añadir algo descargado de una tienda (desktop/src/window.rs).
        window.addEventListener("wavyn:library", onChange);

        return () => window.removeEventListener("wavyn:library", onChange);
    }, [reload]);

    /** De uno en uno: leerlos usa el disco y la aplicación solo procesa uno a la vez. */
    const importFiles = useCallback(
        async (files: File[]) => {
            for (const file of files) {
                setImporting({ name: file.name, progress: 0 });

                try {
                    const { app, outcome } = await LibraryService.importFile(file, progress =>
                        setImporting({ name: file.name, progress })
                    );

                    toast.success({ title: OUTCOMES[outcome](), message: `${app.name} ${app.version_name}` });
                } catch (importError) {
                    toast.error({ title: t("droid.library.cantAdd", { name: file.name }), message: errorMessage(importError) });
                }
            }

            setImporting(null);
            await reload();
        },
        [reload, toast]
    );

    return { apps, error, importing, reload, importFiles };
}
