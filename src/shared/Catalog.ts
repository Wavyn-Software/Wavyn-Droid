// src/shared/Catalog.ts

/** Una aplicación del catálogo de F-Droid (desktop/src/server/fdroid/catalog.rs). */
export interface CatalogApp {
    package: string;
    name: string;
    summary: string;
    /** Su ruta en el repositorio. */
    icon: string | null;
}

export interface CatalogResults {
    apps: CatalogApp[];
    total: number;
    pages: number;
}

export interface CatalogName {
    id: string;
    name: string;
}

/** La versión que mejor funciona en este equipo. */
export interface CatalogVersion {
    version_code: number;
    version_name: string;
    size: number;
    architectures: string[];
}

export interface CatalogDetails extends CatalogApp {
    description: string;
    author: string | null;
    license: string | null;
    website: string | null;
    source_code: string | null;
    updated_at: number;
    /** `null`: ninguna sirve para este equipo o son de otro desarrollador que la de la biblioteca. */
    version: CatalogVersion | null;
    warnings: CatalogName[];
}

export interface CatalogState {
    refreshing: boolean;
    /** Cuándo publicó F-Droid el catálogo que hay. `null`: no se ha descargado. */
    timestamp: number | null;
    /** La réplica oficial más rápida. */
    mirror: string | null;
    error: string | null;
}

export interface AppDownload {
    package: string;
    name: string;
    version_name: string;
    status: "waiting" | "downloading" | "importing" | "done" | "error";
    downloaded: number;
    total: number;
    error: string | null;
}

export const isFinished = ({ status }: AppDownload) => status === "done" || status === "error";
