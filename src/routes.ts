// src/routes.ts

import { index, type RouteConfig, route } from "@react-router/dev/routes";

/** La página es una SPA (react-router.config.ts): la API (/api) la sirve la aplicación de escritorio (desktop/src/server). */
export default [
    index("./routes/home.tsx"),
    route("catalog", "./routes/catalog.tsx"),
    route("settings", "./routes/settings.tsx"),
    route("android", "./routes/android.tsx"),
    route("update", "./routes/update.tsx"),
    route("changelog", "./routes/changelog.tsx")
] satisfies RouteConfig;
