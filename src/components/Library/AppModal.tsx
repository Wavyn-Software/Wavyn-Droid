// src/components/Library/AppModal.tsx

import { Download, Play, Search, Trash2, TriangleAlert } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Link } from "react-router";

import Modal from "@wavyn/core/components/ui/Modal";

import AppIcon from "@/components/Library/AppIcon";
import { dateTime, fileSize } from "@/lib/format";
import LibraryService from "@/services/LibraryService";
import { runPath } from "@/shared/Android";
import { APP_SOURCES, type AppEvent, compatibilityWarning, type ListedApp } from "@/shared/Library";
import { storePage } from "@/shared/Store";

const EVENTS: Record<AppEvent["event"], string> = { imported: "Añadida", updated: "Actualizada" };

interface Props {
    app: ListedApp;
    onUninstall: () => void;
    onClose: () => void;
}

function Detail({ label, children }: Readonly<{ label: string; children: ReactNode }>) {
    return (
        <div>
            <dt>{label}</dt>
            <dd>{children}</dd>
        </div>
    );
}

/** Todo lo de una aplicación de la biblioteca: lo que dice su APK, dónde actualizarla y su historial. */
export default function AppModal({ app, onUninstall, onClose }: Readonly<Props>) {
    const [history, setHistory] = useState<AppEvent[]>([]);

    // Al cambiar de versión hay una entrada nueva.
    useEffect(() => {
        LibraryService.history(app.package)
            .then(setHistory)
            .catch((error: unknown) => console.warn("[Library] No se pudo leer el historial:", error));
    }, [app.package, app.updated_at]);

    const warning = compatibilityWarning(app);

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
                        sources={app.icon ? [LibraryService.icon(app)] : []}
                        size={56}
                    />

                    <div>
                        <strong>{app.version_name}</strong>
                        <small>{app.package}</small>
                    </div>

                    <Link
                        to={runPath(app.package)}
                        className="panel-button panel-button--primary"
                    >
                        <Play size={14} />
                        Ejecutar
                    </Link>

                    {app.update && (
                        <a
                            className="panel-button"
                            href={app.update.url}
                        >
                            <Download size={14} />
                            Actualizar a la {app.update.version_name}
                        </a>
                    )}

                    {!app.update && (
                        <a
                            className="panel-button"
                            href={storePage(app.package)}
                            title="Buscarla en la tienda"
                        >
                            <Search size={14} />
                            Ver en APKMirror
                        </a>
                    )}

                    <button
                        type="button"
                        className="panel-button panel-button--danger"
                        onClick={onUninstall}
                    >
                        <Trash2 size={14} />
                        Desinstalar
                    </button>
                </header>

                {warning && (
                    <p className="catalog-warnings">
                        <TriangleAlert size={14} />
                        {warning}
                    </p>
                )}

                <details className="app-modal__list">
                    <summary>Detalles técnicos</summary>

                    <dl className="app-modal__details">
                        <Detail label="Origen">{APP_SOURCES[app.source]}</Detail>
                        <Detail label="Tamaño">{fileSize(app.size)}</Detail>
                        <Detail label="Código de versión">{app.version_code}</Detail>
                        <Detail label="Android mínimo">API {app.min_sdk}</Detail>
                        <Detail label="Pensada para">API {app.target_sdk}</Detail>
                        <Detail label="Arquitecturas">{app.architectures.join(", ") || "Cualquiera"}</Detail>
                        <Detail label="Certificado (SHA-256)">
                            <code>{app.certificate}</code>
                        </Detail>
                        <Detail label="Archivo (SHA-256)">
                            <code>{app.sha256}</code>
                        </Detail>
                    </dl>
                </details>

                <details className="app-modal__list">
                    <summary>Permisos ({app.permissions.length})</summary>

                    <ul>
                        {app.permissions.map(permission => (
                            <li key={permission}>
                                <code>{permission}</code>
                            </li>
                        ))}
                    </ul>
                </details>

                <details className="app-modal__list">
                    <summary>Historial</summary>

                    <ul>
                        {history.map(event => (
                            <li key={`${event.at}-${event.version_code}`}>
                                {dateTime(event.at)} · {EVENTS[event.event]} · {event.version_name} · {APP_SOURCES[event.source]}
                            </li>
                        ))}
                    </ul>
                </details>
            </div>
        </Modal>
    );
}
