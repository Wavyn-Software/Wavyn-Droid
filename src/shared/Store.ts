// src/shared/Store.ts

/**
 * APKMirror: se abre en la ventana y lo que se descarga en ella va a la biblioteca
 * (desktop/src/server/library/apkmirror.rs).
 */
export const STORE_URL = "https://www.apkmirror.com/";

const search = (text: string) => `${STORE_URL}?${new URLSearchParams({ post_type: "app_release", searchtype: "app", s: text })}`;

/** Un enlace pegado de la tienda, para abrirlo tal cual. */
function pastedLink(text: string) {
    const url = URL.parse(/^https?:/i.test(text) ? text : `https://${text}`);

    if (!url || !/(^|\.)apkmirror\.com$/.test(url.hostname)) return null;
    url.protocol = "https:";

    return url.href;
}

/** La página de la tienda para lo que se ha escrito: un nombre, un paquete, un enlace o nada. */
export const storePage = (text: string) => pastedLink(text) ?? (text ? search(text) : STORE_URL);
