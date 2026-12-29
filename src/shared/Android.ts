// src/shared/Android.ts

export type Device = "phone" | "tablet";

export interface AndroidScreen {
    device: Device;
    landscape: boolean;
}

export type AndroidPhase = "off" | "starting" | "ready" | "stopping" | "failed";

/** Cómo está Android (desktop/src/server/android/mod.rs). */
export interface AndroidStatus {
    /** Si este PC tiene los archivos de Android. */
    installed: boolean;
    phase: AndroidPhase;
    /** Lo que está haciendo. */
    step: string;
    /** Lo que lleva descargado, en bytes, mientras descarga Android (la primera vez). */
    download: [done: number, total: number] | null;
    /** La aplicación abierta, o la que se quería abrir. */
    package: string | null;
    name: string | null;
    error: string | null;
    screen: AndroidScreen;
    size: [width: number, height: number];
    /** El lado del cuadrado en cuyo centro está la pantalla. */
    side: number;
    /** De la conexión con la pantalla. Solo mientras está lista. */
    password: string | null;
}

/** Una aplicación en marcha. En `?app=`: con puntos en la ruta parecería un archivo. */
const appPath = (page: string) => (packageName: string) => `/${page}?${new URLSearchParams({ app: packageName })}`;

export const runPath = appPath("run");
/** Los enlaces para OBS. */
export const panelPath = appPath("panel");
export const overlayPath = appPath("overlay");
