// src/services/AndroidService.ts

import { apiRequest } from "@wavyn/core/lib/api";

import type { AndroidCatalog, AndroidProfile, AndroidProfileOptions, AndroidStatus } from "@/shared/Android";

const profile = (id: string) => `/api/android/profiles/${encodeURIComponent(id)}`;

/** La API de Android de la aplicación (desktop/src/server/android/routes.rs). */
const AndroidService = {
    status: () => apiRequest<AndroidStatus>("/api/android"),
    catalog: () => apiRequest<AndroidCatalog>("/api/android/catalog"),

    /** `licenses`: el hash del texto de cada licencia aceptada, por su id. */
    install: (image: string, licenses: Record<string, string>) =>
        apiRequest("/api/android/install", { method: "POST", body: { image, licenses } }),
    cancelInstall: () => apiRequest("/api/android/install", { method: "DELETE" }),

    createProfile: (options: AndroidProfileOptions) =>
        apiRequest<AndroidProfile>("/api/android/profiles", { method: "POST", body: options }),
    deleteProfile: (id: string) => apiRequest(profile(id), { method: "DELETE" }),
    start: (id: string) => apiRequest(`${profile(id)}/start`, { method: "POST" }),
    stop: (id: string) => apiRequest(`${profile(id)}/stop`, { method: "POST" })
};

export default AndroidService;
