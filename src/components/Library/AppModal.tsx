// src/components/Library/AppModal.tsx

import { t } from "@wavyn/core/i18n";
import { Download, Play, Search, Trash2, TriangleAlert } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Link } from "react-router";

import Modal from "@wavyn/core/components/ui/Modal";

import AppIcon from "@/components/Library/AppIcon";
import { dateTime, fileSize } from "@/lib/format";
import LibraryService from "@/services/LibraryService";
import { runPath } from "@/shared/Android";
import { sourceName, type AppEvent, compatibilityWarning, type ListedApp } from "@/shared/Library";
import { storePage } from "@/shared/Store";

const eventName = (event: AppEvent["event"]) => (event === "imported" ? t("droid.app.imported") : t("droid.app.updated"));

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
                        {t("droid.android.run")}
                    </Link>

                    {app.update && (
                        <a
                            className="panel-button"
                            href={app.update.url}
                        >
                            <Download size={14} />
                            {t("droid.app.updateTo", { version: app.update.version_name })}
                        </a>
                    )}

                    {!app.update && (
                        <a
                            className="panel-button"
                            href={storePage(app.package)}
                            title={t("droid.app.searchStoreTitle")}
                        >
                            <Search size={14} />
                            {t("droid.app.viewStore")}
                        </a>
                    )}

                    <button
                        type="button"
                        className="panel-button panel-button--danger"
                        onClick={onUninstall}
                    >
                        <Trash2 size={14} />
                        {t("droid.home.uninstall")}
                    </button>
                </header>

                {warning && (
                    <p className="catalog-warnings">
                        <TriangleAlert size={14} />
                        {warning}
                    </p>
                )}

                <details className="app-modal__list">
                    <summary>{t("droid.app.technical")}</summary>

                    <dl className="app-modal__details">
                        <Detail label={t("droid.app.source")}>{sourceName(app.source)}</Detail>
                        <Detail label={t("droid.app.size")}>{fileSize(app.size)}</Detail>
                        <Detail label={t("droid.app.versionCode")}>{app.version_code}</Detail>
                        <Detail label={t("droid.app.minSdk")}>API {app.min_sdk}</Detail>
                        <Detail label={t("droid.app.targetSdk")}>API {app.target_sdk}</Detail>
                        <Detail label={t("droid.app.architectures")}>{app.architectures.join(", ") || t("droid.app.any")}</Detail>
                        <Detail label={t("droid.app.certificate")}>
                            <code>{app.certificate}</code>
                        </Detail>
                        <Detail label={t("droid.app.file")}>
                            <code>{app.sha256}</code>
                        </Detail>
                    </dl>
                </details>

                <details className="app-modal__list">
                    <summary>
                        {t("droid.app.permissions")} ({app.permissions.length})
                    </summary>

                    <ul>
                        {app.permissions.map(permission => (
                            <li key={permission}>
                                <code>{permission}</code>
                            </li>
                        ))}
                    </ul>
                </details>

                <details className="app-modal__list">
                    <summary>{t("droid.app.history")}</summary>

                    <ul>
                        {history.map(event => (
                            <li key={`${event.at}-${event.version_code}`}>
                                {dateTime(event.at)} · {eventName(event.event)} · {event.version_name} ·{" "}
                                {sourceName(event.source)}
                            </li>
                        ))}
                    </ul>
                </details>
            </div>
        </Modal>
    );
}
