// src/shared/Library.ts

import type { AndroidKind } from "@/shared/Android";
import type { CatalogVersion } from "@/shared/Catalog";

export type AppSource = "file" | "fdroid";

export const APP_SOURCES: Record<AppSource, string> = { file: "Archivo", fdroid: "F-Droid" };

/** Una aplicación de la biblioteca (desktop/src/server/library/store.rs). */
export interface LibraryApp {
    package: string;
    name: string;
    version_name: string;
    version_code: number;
    min_sdk: number;
    target_sdk: number;
    /** Vacío: funciona en cualquiera. */
    architectures: string[];
    permissions: string[];
    /** SHA-256 del certificado con el que está firmada. */
    certificate: string;
    sha256: string;
    size: number;
    icon: boolean;
    recommended: AndroidKind;
    /** El que ha elegido el usuario en lugar del recomendado. */
    kind: AndroidKind | null;
    source: AppSource;
    auto_update: boolean;
    imported_at: number;
    updated_at: number;
}

/** Como la da la lista: con la versión nueva que hay en el catálogo, si la hay. */
export interface ListedApp extends LibraryApp {
    update: CatalogVersion | null;
}

export interface AppEvent {
    at: number;
    event: "imported" | "updated";
    version_name: string;
    version_code: number;
    source: AppSource;
}

export interface ImportResult {
    app: LibraryApp;
    outcome: "imported" | "updated" | "already";
}
