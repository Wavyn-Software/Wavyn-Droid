// src/hooks/useFileDrop.ts

import { useEffect, useRef, useState } from "react";

const hasFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;

/** Recibe los archivos que se sueltan en cualquier parte de la ventana. Devuelve si hay alguno encima. */
export default function useFileDrop(onDrop: (files: File[]) => void) {
    const [over, setOver] = useState(false);
    const handler = useRef(onDrop);

    useEffect(() => {
        handler.current = onDrop;
    }, [onDrop]);

    useEffect(() => {
        // Se entra y se sale de cada elemento por el que pasa: está fuera cuando se ha salido de todos.
        let depth = 0;

        const enter = (event: DragEvent) => {
            if (!hasFiles(event)) return;

            depth++;
            setOver(true);
        };
        const leave = (event: DragEvent) => {
            if (hasFiles(event) && --depth <= 0) {
                depth = 0;
                setOver(false);
            }
        };
        // Sin esto, la ventana abriría el archivo en lugar de la página.
        const move = (event: DragEvent) => {
            if (hasFiles(event)) event.preventDefault();
        };
        const drop = (event: DragEvent) => {
            if (!hasFiles(event)) return;

            event.preventDefault();
            depth = 0;
            setOver(false);

            const files = [...(event.dataTransfer?.files ?? [])];

            if (files.length > 0) handler.current(files);
        };

        window.addEventListener("dragenter", enter);
        window.addEventListener("dragleave", leave);
        window.addEventListener("dragover", move);
        window.addEventListener("drop", drop);

        return () => {
            window.removeEventListener("dragenter", enter);
            window.removeEventListener("dragleave", leave);
            window.removeEventListener("dragover", move);
            window.removeEventListener("drop", drop);
        };
    }, []);

    return over;
}
