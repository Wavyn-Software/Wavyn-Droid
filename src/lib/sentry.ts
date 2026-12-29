// src/lib/sentry.ts

/**
 * Sentry de las páginas (src/entry.client.tsx); la aplicación de escritorio tiene su copia del DSN (desktop/src/app.rs).
 * No es un secreto: solo permite enviar errores. Vacío, Sentry queda apagado.
 */
const DSN = "https://9167a30e6e474390767c42818554a247@o4512566487482368.ingest.de.sentry.io/4512682024697936";

/** Solo en el build de producción: en desarrollo no llegan los errores de lo que se está editando. */
export const SENTRY_DSN = import.meta.env.PROD ? DSN : "";

/** wavyn-droid@<versión>, de Vite (vite.config.ts): la misma que envía la aplicación de escritorio. */
export const SENTRY_RELEASE = __SENTRY_RELEASE__;
