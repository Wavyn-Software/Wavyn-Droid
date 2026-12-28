// src/components/Library/AppIcon.tsx

import { Package } from "lucide-react";
import { useState } from "react";

interface Props {
    /** Las direcciones en las que está, por orden: se usa la primera que se pueda cargar. */
    sources: string[];
    size?: number;
}

/** El icono de una aplicación, o uno genérico si no tiene o no se puede cargar. */
export default function AppIcon({ sources, size = 44 }: Readonly<Props>) {
    const [failed, setFailed] = useState<string[]>([]);

    const src = sources.find(source => !failed.includes(source));

    return (
        <span
            className="app-icon"
            style={{ width: size, height: size }}
        >
            {src ? (
                <img
                    src={src}
                    alt=""
                    loading="lazy"
                    referrerPolicy="no-referrer"
                    onError={() => setFailed(list => [...list, src])}
                />
            ) : (
                <Package size={size / 2} />
            )}
        </span>
    );
}
