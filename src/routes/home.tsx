// src/routes/home.tsx

import { FolderPlus, LayoutGrid, PackageOpen, RefreshCw, Search, Settings } from "lucide-react";
import { useRef, useState } from "react";
import { Link } from "react-router";

import Select from "@wavyn/core/components/ui/Select";
import Skeleton from "@wavyn/core/components/ui/Skeleton";
import { useToast } from "@wavyn/core/toast/ToastContext";

import DownloadList from "@/components/Catalog/DownloadList";
import AppIcon from "@/components/Library/AppIcon";
import AppModal from "@/components/Library/AppModal";
import ProgressBar from "@/components/ui/ProgressBar";
import { APP_VERSION } from "@/config/app";
import useDownloads from "@/hooks/useDownloads";
import useFileDrop from "@/hooks/useFileDrop";
import useLibrary from "@/hooks/useLibrary";
import { errorMessage, searchText } from "@/lib/format";
import CatalogService from "@/services/CatalogService";
import LibraryService from "@/services/LibraryService";
import { ANDROID_KINDS, type AndroidKind } from "@/shared/Android";
import type { LibraryApp } from "@/shared/Library";

const FILES = ".apk,.apks,.xapk,.apkm";

type Sort = "name" | "updated" | "imported";

const SORTS: { value: Sort; label: string }[] = [
    { value: "name", label: "Por nombre" },
    { value: "updated", label: "Últimas actualizadas" },
    { value: "imported", label: "Últimas añadidas" }
];

const FILTERS: { value: AndroidKind | "all"; label: string }[] = [
    { value: "all", label: "Todas" },
    ...(Object.keys(ANDROID_KINDS) as AndroidKind[]).map(value => ({ value, label: ANDROID_KINDS[value].label }))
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
    const downloads = useDownloads(reload);

    const [search, setSearch] = useState("");
    const [sort, setSort] = useState<Sort>("name");
    const [filter, setFilter] = useState<AndroidKind | "all">("all");
    const [selected, setSelected] = useState<string | null>(null);
    const [checking, setChecking] = useState(false);

    const inputRef = useRef<HTMLInputElement>(null);

    function add(files: File[]) {
        if (!importing) void importFiles(files);
    }

    const over = useFileDrop(add);

    /** Las que se actualizan solas empiezan a descargarse; las demás solo se marcan. */
    async function checkUpdates() {
        setChecking(true);

        try {
            await CatalogService.checkUpdates();
            toast.success({ title: "Actualizaciones", message: "Se han buscado versiones nuevas de tus aplicaciones." });
        } catch (checkError) {
            toast.error({ title: "No se pudieron buscar actualizaciones", message: errorMessage(checkError) });
        } finally {
            setChecking(false);
            await Promise.all([reload(), downloads.refresh()]);
        }
    }

    const query = searchText(search.trim());
    const shown = (apps ?? [])
        .filter(app => searchText(`${app.name} ${app.package}`).includes(query))
        .filter(app => filter === "all" || (app.kind ?? app.recommended) === filter)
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

            <DownloadList list={downloads} />

            {error && <div className="android-notice android-notice--error">{error}</div>}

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
                    <span>o pulsa para elegirlo. También valen los APKS, XAPK y APKM. En el catálogo tienes aplicaciones libres.</span>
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
                            label="Tipo de Android"
                            size="sm"
                            value={filter}
                            options={FILTERS}
                            onChange={setFilter}
                        />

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

                    {shown.length === 0 && <p className="android-empty">Ninguna aplicación coincide.</p>}

                    <ul className="app-grid">
                        {shown.map(app => (
                            <li key={app.package}>
                                <button
                                    type="button"
                                    className="app-card"
                                    onClick={() => setSelected(app.package)}
                                >
                                    <AppIcon sources={app.icon ? [LibraryService.icon(app)] : []} />

                                    <span className="app-card__text">
                                        <strong>{app.name}</strong>
                                        <small>{app.version_name}</small>
                                    </span>

                                    {app.update && <span className="app-card__update">{app.update.version_name}</span>}
                                </button>
                            </li>
                        ))}
                    </ul>
                </>
            )}

            {current && (
                <AppModal
                    app={current}
                    onUpdate={() => void downloads.start(current.package)}
                    onChanged={reload}
                    onClose={() => setSelected(null)}
                />
            )}

            {over && !importing && (
                <div className="library-drop">
                    <PackageOpen size={40} />
                    <strong>Suelta para añadirlo a la biblioteca</strong>
                </div>
            )}
        </main>
    );
}
