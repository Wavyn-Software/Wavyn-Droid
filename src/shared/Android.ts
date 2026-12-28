// src/shared/Android.ts

/** Lo que tiene Android de Google (desktop/src/server/android/catalog.rs). */
export type AndroidKind = "standard" | "google_apis" | "google_play";

export const ANDROID_KINDS: Record<AndroidKind, { label: string; description: string }> = {
    standard: { label: "Estándar", description: "Sin nada de Google. La que menos ocupa y consume." },
    google_apis: { label: "Google APIs", description: "Con los servicios de Google, sin Play Store." },
    google_play: { label: "Google Play", description: "Con los servicios de Google y Play Store." }
};

/** La versión comercial de cada API. */
const ANDROID_VERSIONS: Record<number, string> = { 30: "11", 31: "12", 32: "12L", 33: "13", 34: "14", 35: "15", 36: "16" };

export const androidVersion = (api: number) => (ANDROID_VERSIONS[api] ? `Android ${ANDROID_VERSIONS[api]}` : `API ${api}`);

export interface AndroidImage {
    path: string;
    api: number;
    kind: AndroidKind;
    installed: boolean;
    /** Bytes que faltan por descargar para usarla, con el emulador y adb si no están. */
    download: number;
    /** Las licencias de lo que falta. */
    licenses: string[];
}

export interface AndroidLicense {
    id: string;
    text: string;
    hash: string;
}

export interface AndroidCatalog {
    images: AndroidImage[];
    licenses: Record<string, AndroidLicense>;
}

export interface AndroidProfileOptions {
    name: string;
    image: string;
    width: number;
    height: number;
    density: number;
    ram_mb: number;
    cores: number;
}

export interface AndroidProfile extends AndroidProfileOptions {
    id: string;
    /** `null`: cerrado. */
    phase: "starting" | "running" | "stopping" | null;
    /** Por qué se cerró solo la última vez. */
    error: string | null;
}

export interface AndroidStatus {
    sdk: { path: string; emulator: string | null; adb: string | null };
    /** En MB. */
    memory: { total: number; free: number };
    install: {
        status: "idle" | "downloading" | "unpacking" | "error";
        package: string | null;
        downloaded: number;
        total: number;
        error: string | null;
    };
    profiles: AndroidProfile[];
}

/** `system-images;android-34;google_apis;x86_64` → «Android 14 · Google APIs». */
export function describeImage(path: string) {
    const [, android, tag] = path.split(";");
    const kind: AndroidKind =
        tag === "google_apis" ? "google_apis" : tag === "google_apis_playstore" ? "google_play" : "standard";

    return `${androidVersion(Number(android?.replace("android-", "")))} · ${ANDROID_KINDS[kind].label}`;
}
