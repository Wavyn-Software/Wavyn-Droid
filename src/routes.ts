// src/routes.ts

import { index, type RouteConfig, route } from "@react-router/dev/routes";

/** La página es una SPA (react-router.config.ts): la API (/api) la sirve la aplicación de escritorio (desktop/src/server). */
export default [
    index("./routes/home.tsx"),
    route("update", "./routes/update.tsx"),
    route("changelog", "./routes/changelog.tsx")
] satisfies RouteConfig;
