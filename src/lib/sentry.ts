// src/lib/sentry.ts

/**
 * Sentry de las páginas (src/entry.client.tsx); la aplicación de escritorio tiene su copia del DSN (desktop/src/app.rs).
 * No es un secreto: solo permite enviar errores. Vacío, Sentry queda apagado.
 */
const DSN = "";

/** Solo en el build de producción: en desarrollo no llegan los errores de lo que se está editando. */
export const SENTRY_DSN = import.meta.env.PROD ? DSN : "";

/** wavyn-droid@<versión>, de Vite (vite.config.ts): la misma que envía la aplicación de escritorio. */
export const SENTRY_RELEASE = __SENTRY_RELEASE__;
