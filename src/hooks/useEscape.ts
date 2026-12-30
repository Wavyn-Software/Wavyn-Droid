// src/hooks/useEscape.ts

import { useEffect } from "react";

/** Hace algo al pulsar Esc en la página. Sobre un diálogo, como el tutorial, Esc es suyo. */
export default function useEscape(active: boolean, onEscape: () => void) {
    useEffect(() => {
        if (!active) return;

        function handleKey(event: KeyboardEvent) {
            if (event.key !== "Escape" || event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
            if (document.querySelector("dialog[open], [role=dialog]")) return;

            event.preventDefault();
            // La pantalla de Android la mandaría como una tecla más, y ahí Esc no hace de «Atrás»
            if (event.target instanceof HTMLCanvasElement) event.stopPropagation();
            if (event.type === "keydown" && !event.repeat) onEscape();
        }

        // Antes de que le llegue a la pantalla, que se queda con el teclado
        window.addEventListener("keydown", handleKey, true);
        window.addEventListener("keyup", handleKey, true);

        return () => {
            window.removeEventListener("keydown", handleKey, true);
            window.removeEventListener("keyup", handleKey, true);
        };
    }, [active, onEscape]);
}
