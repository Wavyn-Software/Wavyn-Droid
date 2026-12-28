// src/components/Catalog/CatalogModal.tsx

import { Check, Download, ExternalLink, LoaderCircle, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";

import Modal from "@wavyn/core/components/ui/Modal";
import Skeleton from "@wavyn/core/components/ui/Skeleton";

import AppIcon from "@/components/Library/AppIcon";
import { errorMessage, fileSize } from "@/lib/format";
import CatalogService from "@/services/CatalogService";
import type { CatalogApp, CatalogDetails } from "@/shared/Catalog";
import type { LibraryApp } from "@/shared/Library";

interface Props {
    app: CatalogApp;
    mirror: string | null;
    /** La que hay en la biblioteca. */
    owned: LibraryApp | undefined;
    downloading: boolean;
    onDownload: () => void;
    onClose: () => void;
}

/** Las descripciones de F-Droid pueden traer HTML: se muestran como texto. */
function plainText(html: string) {
    const text = html.replace(/<br\s*\/?>|<\/(p|li|ul|ol)>/gi, "\n");

    return new DOMParser().parseFromString(text, "text/html").body.textContent.replace(/\s*\n\s*\n\s*/g, "\n\n").trim();
}

/** Una aplicación del catálogo, con lo que hace falta saber antes de descargarla. */
export default function CatalogModal({ app, mirror, owned, downloading, onDownload, onClose }: Readonly<Props>) {
    const [details, setDetails] = useState<CatalogDetails | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        CatalogService.details(app.package)
            .then(setDetails)
            .catch((loadError: unknown) => setError(errorMessage(loadError)));
    }, [app.package]);

    const version = details?.version;
    const upToDate = owned !== undefined && (!version || version.version_code <= owned.version_code);

    return (
        <Modal
            open
            size="lg"
            title={app.name}
            onClose={onClose}
        >
            <div className="app-modal">
                <header className="app-modal__header">
                    <AppIcon
                        sources={CatalogService.icons(app, mirror)}
                        size={56}
                    />

                    <div>
                        <strong>{version ? `${version.version_name} · ${fileSize(version.size)}` : app.name}</strong>
                        <small>{[details?.author, details?.license, app.package].filter(Boolean).join(" · ")}</small>
                    </div>

                    <button
                        type="button"
                        className="panel-button panel-button--primary"
                        disabled={!version || downloading || upToDate}
                        onClick={onDownload}
                    >
                        {downloading ? <LoaderCircle size={14} /> : upToDate ? <Check size={14} /> : <Download size={14} />}
                        {downloading ? "Descargando" : upToDate ? "En la biblioteca" : owned ? "Actualizar" : "Añadir"}
                    </button>
                </header>

                {error && <div className="android-notice android-notice--error">{error}</div>}
                {!details && !error && <Skeleton height={120} />}

                {details && !version && (
                    <div className="android-notice android-notice--error">
                        {owned
                            ? "La que tienes está firmada por otro desarrollador: no se puede actualizar desde aquí."
                            : "No tiene ninguna versión que funcione en este equipo."}
                    </div>
                )}

                {details && details.warnings.length > 0 && (
                    <p className="catalog-warnings">
                        <TriangleAlert size={14} />
                        F-Droid avisa: {details.warnings.map(({ name }) => name).join(", ")}.
                    </p>
                )}

                {details && <p className="catalog-description">{plainText(details.description || details.summary)}</p>}

                {details && (
                    <p className="catalog-links">
                        {details.website && (
                            <a
                                href={details.website}
                                target="_blank"
                                rel="noreferrer"
                            >
                                Sitio web
                                <ExternalLink size={12} />
                            </a>
                        )}

                        {details.source_code && (
                            <a
                                href={details.source_code}
                                target="_blank"
                                rel="noreferrer"
                            >
                                Código fuente
                                <ExternalLink size={12} />
                            </a>
                        )}
                    </p>
                )}
            </div>
        </Modal>
    );
}
