// src/routes.ts

import { index, type RouteConfig, route } from "@react-router/dev/routes";

/** La página es una SPA (react-router.config.ts): la API (/api) la sirve la aplicación de escritorio (desktop/src/server). */
export default [
    index("./routes/home.tsx"),
    route("catalog", "./routes/catalog.tsx"),
    route("run", "./routes/run.tsx"),
    route("panel", "./routes/panel.tsx"),
    route("overlay", "./routes/overlay.tsx"),
    route("settings", "./routes/settings.tsx"),
    route("update", "./routes/update.tsx"),
    route("changelog", "./routes/changelog.tsx")
] satisfies RouteConfig;
