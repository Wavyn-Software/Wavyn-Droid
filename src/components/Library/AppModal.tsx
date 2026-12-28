// src/components/Library/AppModal.tsx

import { Download, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";

import { PanelField, Switch } from "@wavyn/core/components/Panel/Fields";
import ConfirmButton from "@wavyn/core/components/ui/ConfirmButton";
import Modal from "@wavyn/core/components/ui/Modal";
import Select from "@wavyn/core/components/ui/Select";
import { useToast } from "@wavyn/core/toast/ToastContext";

import AppIcon from "@/components/Library/AppIcon";
import { dateTime, errorMessage, fileSize } from "@/lib/format";
import LibraryService from "@/services/LibraryService";
import { ANDROID_KINDS, type AndroidKind, androidVersion } from "@/shared/Android";
import { APP_SOURCES, type AppEvent, type ListedApp } from "@/shared/Library";

const EVENTS: Record<AppEvent["event"], string> = { imported: "Añadida", updated: "Actualizada" };

interface Props {
    app: ListedApp;
    onUpdate: () => void;
    onChanged: () => Promise<void>;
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

/** Todo lo de una aplicación de la biblioteca: lo que dice su APK, su configuración y su historial. */
export default function AppModal({ app, onUpdate, onChanged, onClose }: Readonly<Props>) {
    const toast = useToast();
    const [history, setHistory] = useState<AppEvent[]>([]);
    const [busy, setBusy] = useState(false);

    // Al cambiar de versión hay una entrada nueva.
    useEffect(() => {
        LibraryService.history(app.package)
            .then(setHistory)
            .catch((error: unknown) => console.warn("[Library] No se pudo leer el historial:", error));
    }, [app.package, app.updated_at]);

    async function run(title: string, action: () => Promise<unknown>) {
        setBusy(true);

        try {
            await action();
            await onChanged();
        } catch (error) {
            toast.error({ title, message: errorMessage(error) });
        } finally {
            setBusy(false);
        }
    }

    const kinds = (Object.keys(ANDROID_KINDS) as AndroidKind[]).map(value => ({
        value,
        ...ANDROID_KINDS[value],
        tag: value === app.recommended ? "Recomendado" : undefined
    }));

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

                    {app.update && (
                        <button
                            type="button"
                            className="panel-button panel-button--primary"
                            onClick={() => {
                                onUpdate();
                                onClose();
                            }}
                        >
                            <Download size={14} />
                            Actualizar a la {app.update.version_name}
                        </button>
                    )}

                    <ConfirmButton
                        className="panel-button panel-button--danger"
                        message={`¿Borrar «${app.name}» de la biblioteca?`}
                        disabled={busy}
                        onConfirm={() =>
                            void run("No se pudo borrar", async () => {
                                await LibraryService.remove(app.package);
                                onClose();
                            })
                        }
                    >
                        <Trash2 size={14} />
                        Borrar
                    </ConfirmButton>
                </header>

                <PanelField
                    label="Tipo de Android"
                    description="El recomendado es orientativo: sale de lo que declara el APK. Si algo no funciona, prueba con otro."
                >
                    <Select
                        label="Tipo de Android"
                        value={app.kind ?? app.recommended}
                        options={kinds}
                        disabled={busy}
                        onChange={kind =>
                            void run("No se pudo cambiar", () =>
                                LibraryService.change(app.package, { kind: kind === app.recommended ? null : kind })
                            )
                        }
                    />
                </PanelField>

                <PanelField description="Cuando el catálogo tiene una versión nueva del mismo desarrollador.">
                    <Switch
                        label="Actualizar automáticamente"
                        checked={app.auto_update}
                        disabled={busy}
                        onChange={enabled =>
                            void run("No se pudo cambiar", () => LibraryService.change(app.package, { auto_update: enabled }))
                        }
                    />
                </PanelField>

                <dl className="app-modal__details">
                    <Detail label="Origen">{APP_SOURCES[app.source]}</Detail>
                    <Detail label="Tamaño">{fileSize(app.size)}</Detail>
                    <Detail label="Código de versión">{app.version_code}</Detail>
                    <Detail label="Android mínimo">API {app.min_sdk}</Detail>
                    <Detail label="Pensada para">{androidVersion(app.target_sdk)}</Detail>
                    <Detail label="Arquitecturas">{app.architectures.join(", ") || "Cualquiera"}</Detail>
                    <Detail label="Certificado (SHA-256)">
                        <code>{app.certificate}</code>
                    </Detail>
                    <Detail label="Archivo (SHA-256)">
                        <code>{app.sha256}</code>
                    </Detail>
                </dl>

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
