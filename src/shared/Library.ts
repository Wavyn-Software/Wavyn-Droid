// src/shared/Library.ts

import { t } from "@wavyn/core/i18n";

export type AppSource = "file" | "apkmirror";

export const sourceName = (source: AppSource) => (source === "file" ? t("droid.app.sourceFile") : "APKMirror");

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
    /** Lo que parece usar de Google. Es orientativo. */
    google: "none" | "services" | "store";
    source: AppSource;
    imported_at: number;
    updated_at: number;
}

/** Como la da la lista: con la versión nueva que hay en APKMirror, si la hay (desktop/src/server/library/updates.rs). */
export interface ListedApp extends LibraryApp {
    update: { version_name: string; url: string } | null;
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

/** Lo que puede hacer que no funcione en un Android libre de 64 bits (x86_64), sin nada de Google. */
export function compatibilityWarning({ architectures, google }: LibraryApp) {
    if (architectures.length > 0 && !architectures.includes("x86_64")) return t("droid.app.warningArm");
    if (google === "store") return t("droid.app.warningStore");
    if (google === "services") return t("droid.app.warningServices");

    return null;
}
