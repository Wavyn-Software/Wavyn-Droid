// src/services/LibraryService.ts

import { t } from "@wavyn/core/i18n";
import { apiRequest } from "@wavyn/core/lib/api";

import type { AppEvent, ImportResult, LibraryApp, ListedApp } from "@/shared/Library";

const app = (packageName: string) => `/api/library/${encodeURIComponent(packageName)}`;

/** Envía un archivo a la biblioteca. Con `XMLHttpRequest`, porque `fetch` no dice cuánto lleva enviado. */
function importFile(file: File, onProgress: (fraction: number) => void) {
    return new Promise<ImportResult>((resolve, reject) => {
        const request = new XMLHttpRequest();

        request.open("POST", `/api/library/import?name=${encodeURIComponent(file.name)}`);
        request.responseType = "json";
        request.upload.onprogress = ({ loaded, total }) => onProgress(total ? loaded / total : 0);
        request.onerror = () => reject(new Error(t("droid.library.disconnected")));
        request.onload = () => {
            if (request.status === 200) resolve(request.response as ImportResult);
            else {
                const body = request.response as { error?: string } | null;

                reject(new Error(body?.error ?? t("droid.library.requestFailed", { status: request.status })));
            }
        };
        request.send(file);
    });
}

/** La API de la biblioteca (desktop/src/server/library/routes.rs). */
const LibraryService = {
    list: () => apiRequest<ListedApp[]>("/api/library"),
    checkUpdates: () => apiRequest("/api/library/updates", { method: "POST" }),
    history: (packageName: string) => apiRequest<AppEvent[]>(`${app(packageName)}/history`),
    remove: (packageName: string) => apiRequest(app(packageName), { method: "DELETE" }),
    importFile,

    /** Con la versión en la dirección, el navegador la guarda y no la vuelve a pedir. */
    icon: ({ package: packageName, sha256 }: LibraryApp) => `${app(packageName)}/icon?v=${sha256.slice(0, 12)}`
};

export default LibraryService;
