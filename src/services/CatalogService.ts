// src/services/CatalogService.ts

import { apiRequest } from "@wavyn/core/lib/api";

import type { AppDownload, CatalogApp, CatalogDetails, CatalogName, CatalogResults, CatalogState } from "@/shared/Catalog";

const REPOSITORY = "https://f-droid.org/repo";

const app = (packageName: string) => `/api/catalog/app/${encodeURIComponent(packageName)}`;

/** La API del catálogo y de las descargas (desktop/src/server/fdroid/routes.rs, library/routes.rs). */
const CatalogService = {
    /** Responde cuando el catálogo está al día: la primera vez descarga unos 25 MB. */
    refresh: (force = false) => apiRequest<CatalogState>(`/api/catalog/refresh?force=${force}`, { method: "POST" }),
    status: () => apiRequest<CatalogState>("/api/catalog/status"),
    categories: () => apiRequest<CatalogName[]>("/api/catalog/categories"),
    search: (text: string, category: string, page: number) =>
        apiRequest<CatalogResults>(`/api/catalog?${new URLSearchParams({ text, category, page: String(page) })}`),
    details: (packageName: string) => apiRequest<CatalogDetails>(app(packageName)),

    download: (packageName: string) => apiRequest(app(packageName), { method: "POST" }),
    downloads: () => apiRequest<AppDownload[]>("/api/downloads"),
    /** Cancela una descarga o quita de la lista una que ya ha terminado. */
    cancel: (packageName: string) => apiRequest(`/api/downloads/${encodeURIComponent(packageName)}`, { method: "DELETE" }),
    checkUpdates: () => apiRequest("/api/library/updates", { method: "POST" }),

    /** En la réplica más rápida y, si no está, en F-Droid. */
    icons({ icon }: CatalogApp, mirror: string | null) {
        if (!icon) return [];

        const path = icon.split("/").map(encodeURIComponent).join("/");

        return [...new Set([mirror ?? REPOSITORY, REPOSITORY])].map(repository => `${repository}${path}`);
    }
};

export default CatalogService;
