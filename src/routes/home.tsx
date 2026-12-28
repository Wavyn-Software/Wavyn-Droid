// src/routes/home.tsx

import { FolderPlus, Info, LayoutGrid, PackageOpen, Play, Power, RefreshCw, Search, Settings, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useSearchParams } from "react-router";

import ConfirmModal from "@wavyn/core/components/ui/ConfirmModal";
import Select from "@wavyn/core/components/ui/Select";
import Skeleton from "@wavyn/core/components/ui/Skeleton";
import { useToast } from "@wavyn/core/toast/ToastContext";

import AppIcon from "@/components/Library/AppIcon";
import AppModal from "@/components/Library/AppModal";
import ProgressBar from "@/components/ui/ProgressBar";
import { APP_VERSION } from "@/config/app";
import useAndroid from "@/hooks/useAndroid";
import useFileDrop from "@/hooks/useFileDrop";
import useLibrary from "@/hooks/useLibrary";
import { errorMessage, searchText } from "@/lib/format";
import AndroidService from "@/services/AndroidService";
import LibraryService from "@/services/LibraryService";
import { runPath } from "@/shared/Android";
import type { LibraryApp } from "@/shared/Library";

const FILES = ".apk,.apks,.xapk,.apkm";

type Sort = "name" | "updated" | "imported";

const SORTS: { value: Sort; label: string }[] = [
    { value: "name", label: "Por nombre" },
    { value: "updated", label: "Últimas actualizadas" },
    { value: "imported", label: "Últimas añadidas" }
];

const COMPARE: Record<Sort, (a: LibraryApp, b: LibraryApp) => number> = {
    name: (a, b) => a.name.localeCompare(b.name, "es"),
    updated: (a, b) => b.updated_at - a.updated_at,
    imported: (a, b) => b.imported_at - a.imported_at
};

/** El inicio: la biblioteca de aplicaciones. */
export default function HomePage() {
    const toast = useToast();
    const { apps, error, importing, reload, importFiles } = useLibrary();
    const { status: android, run } = useAndroid();

    const [search, setSearch] = useState("");
    const [sort, setSort] = useState<Sort>("name");
    const [selected, setSelected] = useState<string | null>(null);
    const [removing, setRemoving] = useState<LibraryApp | null>(null);
    const [busy, setBusy] = useState(false);
    const [checking, setChecking] = useState(false);

    const inputRef = useRef<HTMLInputElement>(null);
    const [params, setParams] = useSearchParams();
    /** La que se acaba de descargar de la tienda (desktop/src/window.rs). */
    const added = apps?.find(app => app.package === params.get("added"));

    useEffect(() => {
        if (!added) return;

        toast.success({ title: "En tu biblioteca", message: `${added.name} ${added.version_name}` });
        setParams({}, { replace: true });
    }, [added, setParams, toast]);

    function add(files: File[]) {
        if (!importing) void importFiles(files);
    }

    const over = useFileDrop(add);

    async function checkUpdates() {
        setChecking(true);

        try {
            await LibraryService.checkUpdates();
        } catch (checkError) {
            toast.error({ title: "No se pudieron buscar actualizaciones", message: errorMessage(checkError) });
        } finally {
            setChecking(false);
            await reload();
        }
    }

    async function uninstall(app: LibraryApp) {
        setBusy(true);

        try {
            await LibraryService.remove(app.package);
            toast.success({ title: "Desinstalada", message: app.name });
        } catch (removeError) {
            toast.error({ title: "No se pudo desinstalar", message: errorMessage(removeError) });
        } finally {
            setBusy(false);
            setRemoving(null);
            await reload();
        }
    }

    const query = searchText(search.trim());
    const shown = (apps ?? [])
        .filter(app => searchText(`${app.name} ${app.package}`).includes(query))
        .sort(COMPARE[sort]);
    const current = apps?.find(app => app.package === selected);

    return (
        <main className="home">
            <header className="home-header">
                <div className="home-header__title">
                    <img
                        src="/icon.png"
                        alt=""
                    />

                    <div>
                        <h1>Wavyn - Droid</h1>
                        <p>Tus aplicaciones de Android.</p>
                    </div>
                </div>

                <div className="home-header__actions">
                    <Link
                        to="/update"
                        className="home-header__version"
                        title="Buscar actualizaciones"
                    >
                        v{APP_VERSION}
                    </Link>

                    <Link
                        to="/settings"
                        className="panel-button"
                    >
                        <Settings size={14} />
                        Ajustes
                    </Link>

                    <Link
                        to="/catalog"
                        className="panel-button"
                    >
                        <LayoutGrid size={14} />
                        Catálogo
                    </Link>

                    <button
                        type="button"
                        className="panel-button panel-button--primary"
                        disabled={importing !== null}
                        onClick={() => inputRef.current?.click()}
                    >
                        <FolderPlus size={14} />
                        Añadir APK
                    </button>

                    <input
                        ref={inputRef}
                        type="file"
                        accept={FILES}
                        multiple
                        hidden
                        onChange={({ target }) => {
                            add([...(target.files ?? [])]);
                            // Para poder elegir el mismo otra vez.
                            target.value = "";
                        }}
                    />
                </div>
            </header>

            {android?.package && (android.phase === "ready" || android.phase === "starting") && (
                <div className="android-running">
                    <span>{android.phase === "ready" ? `${android.name ?? android.package} está abierta.` : `${android.step}...`}</span>

                    <Link
                        to={runPath(android.package)}
                        className="panel-button"
                    >
                        <Play size={14} />
                        Ver
                    </Link>

                    <button
                        type="button"
                        className="panel-button panel-button--danger"
                        onClick={() => void run("No se pudo apagar", AndroidService.stop)}
                    >
                        <Power size={14} />
                        Apagar
                    </button>
                </div>
            )}

            {importing && (
                <div className="library-import">
                    <span>
                        {importing.progress < 1 ? "Copiando" : "Leyendo"} {importing.name}...
                    </span>

                    <ProgressBar
                        label={`Añadiendo ${importing.name}`}
                        value={importing.progress < 1 ? importing.progress : undefined}
                    />
                </div>
            )}

            {error && <div className="notice">{error}</div>}

            {!apps && !error && <Skeleton height={76} />}

            {apps?.length === 0 && (
                <button
                    type="button"
                    className="library-empty"
                    disabled={importing !== null}
                    onClick={() => inputRef.current?.click()}
                >
                    <PackageOpen size={32} />
                    <strong>Arrastra aquí un APK</strong>
                    <span>o pulsa para elegirlo. También valen los APKS, XAPK y APKM. En el catálogo tienes las de APKMirror.</span>
                </button>
            )}

            {apps && apps.length > 0 && (
                <>
                    <div className="library-tools">
                        <label className="library-search">
                            <Search size={14} />

                            <input
                                type="search"
                                value={search}
                                placeholder="Buscar en la biblioteca"
                                onChange={({ target }) => setSearch(target.value)}
                            />
                        </label>

                        <Select
                            label="Orden"
                            size="sm"
                            value={sort}
                            options={SORTS}
                            onChange={setSort}
                        />

                        <button
                            type="button"
                            className="panel-button"
                            disabled={checking}
                            onClick={() => void checkUpdates()}
                        >
                            <RefreshCw size={14} />
                            {checking ? "Buscando..." : "Buscar actualizaciones"}
                        </button>
                    </div>

                    {shown.length === 0 && <p className="empty-text">Ninguna aplicación coincide.</p>}

                    <ul className="app-grid">
                        {shown.map(app => (
                            <li
                                key={app.package}
                                className="app-item"
                            >
                                <Link
                                    to={runPath(app.package)}
                                    className="app-card"
                                    title={`Abrir ${app.name}`}
                                >
                                    <AppIcon sources={app.icon ? [LibraryService.icon(app)] : []} />

                                    <span className="app-card__text">
                                        <strong>{app.name}</strong>
                                        <small>{app.version_name}</small>
                                    </span>

                                    {app.update && <span className="app-card__update">{app.update.version_name}</span>}
                                </Link>

                                <div className="app-item__actions">
                                    <button
                                        type="button"
                                        className="panel-button"
                                        onClick={() => setSelected(app.package)}
                                    >
                                        <Info size={12} />
                                        Detalles
                                    </button>

                                    <button
                                        type="button"
                                        className="panel-button panel-button--danger"
                                        onClick={() => setRemoving(app)}
                                    >
                                        <Trash2 size={12} />
                                        Desinstalar
                                    </button>
                                </div>
                            </li>
                        ))}
                    </ul>
                </>
            )}

            {current && (
                <AppModal
                    app={current}
                    onUninstall={() => {
                        setSelected(null);
                        setRemoving(current);
                    }}
                    onClose={() => setSelected(null)}
                />
            )}

            <ConfirmModal
                open={removing !== null}
                title={`¿Desinstalar ${removing?.name ?? ""}?`}
                message="Se borran la aplicación y todos sus datos, también la sesión iniciada en ella."
                confirmText="Desinstalar"
                loadingText="Desinstalando..."
                loading={busy}
                onConfirm={() => removing && void uninstall(removing)}
                onCancel={() => setRemoving(null)}
            />

            {over && !importing && (
                <div className="library-drop">
                    <PackageOpen size={40} />
                    <strong>Suelta para añadirlo a la biblioteca</strong>
                </div>
            )}
        </main>
    );
}
