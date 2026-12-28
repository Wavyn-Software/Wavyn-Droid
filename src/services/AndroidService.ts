// src/services/AndroidService.ts

import { apiRequest } from "@wavyn/core/lib/api";

import type { AndroidScreen, AndroidStatus } from "@/shared/Android";

/** La API de Android (desktop/src/server/android/routes.rs). */
const AndroidService = {
    status: () => apiRequest<AndroidStatus>("/api/android"),
    launch: (packageName: string) => apiRequest("/api/android/launch", { method: "POST", body: { package: packageName } }),
    stop: () => apiRequest("/api/android/stop", { method: "POST" }),
    back: () => apiRequest("/api/android/back", { method: "POST" }),

    setScreen: (packageName: string, screen: AndroidScreen) =>
        apiRequest(`/api/android/apps/${encodeURIComponent(packageName)}/screen`, { method: "PUT", body: screen }),

    screenUrl: () => `${window.location.origin.replace(/^http/, "ws")}/api/android/screen`
};

export default AndroidService;
