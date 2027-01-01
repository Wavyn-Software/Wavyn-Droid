// src/routes/home.tsx

import { getLocale, t } from "@wavyn/core/i18n";
import { FolderPlus, Info, LayoutGrid, PackageOpen, Play, Power, RefreshCw, Search, Settings, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useSearchParams } from "react-router";

import Tutorial from "@wavyn/core/components/Tutorial/Tutorial";
import VersionBadge from "@wavyn/core/components/Update/VersionBadge";
import useAppUpdate from "@wavyn/core/hooks/useAppUpdate";
import ConfirmModal from "@wavyn/core/components/ui/ConfirmModal";
import Select from "@wavyn/core/components/ui/Select";
import Skeleton from "@wavyn/core/components/ui/Skeleton";
import StableLabel from "@wavyn/core/components/ui/StableLabel";
import useSavedState from "@wavyn/core/hooks/useSavedState";
import { isOneOf } from "@wavyn/core/lib/savedState";
import { useToast } from "@wavyn/core/toast/ToastContext";

import AppIcon from "@/components/Library/AppIcon";
import AppModal from "@/components/Library/AppModal";
import ProgressBar from "@/components/ui/ProgressBar";
import { APP_VERSION } from "@/config/app";
import useAndroid from "@/hooks/useAndroid";
import useFileDrop from "@/hooks/useFileDrop";
import useLibrary from "@/hooks/useLibrary";
import { errorMessage, searchText } from "@/lib/format";
import { TUTORIALS } from "@/lib/tutorials";
import AndroidService from "@/services/AndroidService";
import LibraryService from "@/services/LibraryService";
import { runPath } from "@/shared/Android";
import type { LibraryApp } from "@/shared/Library";

const FILES = ".apk,.apks,.xapk,.apkm";

type Sort = "name" | "updated" | "imported";

const SORTS: { value: Sort; label: string }[] = [
    {
        value: "name",
        get label() {
            return t("droid.home.sortName");
        }
    },
    {
        value: "updated",
        get label() {
            return t("droid.home.sortUpdated");
        }
    },
    {
        value: "imported",
        get label() {
            return t("droid.home.sortImported");
        }
    }
];

const isSort = isOneOf(SORTS.map(({ value }) => value));

const COMPARE: Record<Sort, (a: LibraryApp, b: LibraryApp) => number> = {
    name: (a, b) => a.name.localeCompare(b.name, getLocale()),
    updated: (a, b) => b.updated_at - a.updated_at,
    imported: (a, b) => b.imported_at - a.imported_at
};

/** El inicio: la biblioteca de aplicaciones. */
export default function HomePage() {
    const toast = useToast();
    const { apps, error, importing, reload, importFiles } = useLibrary();
    const { status: android, run } = useAndroid();
    const available = useAppUpdate();

    const [search, setSearch] = useState("");
    const [sort, setSort] = useSavedState<Sort>("wavyn.library.sort", "name", isSort);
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

        toast.success({ title: t("droid.home.added"), message: `${added.name} ${added.version_name}` });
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
            toast.error({ title: t("droid.home.cantCheckUpdates"), message: errorMessage(checkError) });
        } finally {
            setChecking(false);
            await reload();
        }
    }

    async function uninstall(app: LibraryApp) {
        setBusy(true);

        try {
            await LibraryService.remove(app.package);
            toast.success({ title: t("droid.home.uninstalled"), message: app.name });
        } catch (removeError) {
            toast.error({ title: t("droid.home.cantUninstall"), message: errorMessage(removeError) });
        } finally {
            setBusy(false);
            setRemoving(null);
            await reload();
        }
    }

    const query = searchText(search.trim());
    const shown = (apps ?? []).filter(app => searchText(`${app.name} ${app.package}`).includes(query)).sort(COMPARE[sort]);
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
                        <p>{t("droid.home.subtitle")}</p>
                    </div>
                </div>

                <div className="home-header__actions">
                    <Tutorial
                        tutorial={TUTORIALS.home}
                        ready={apps !== undefined && apps !== null}
                    />

                    <VersionBadge
                        version={APP_VERSION}
                        available={available}
                    />

                    <Link
                        to="/settings"
                        data-tutorial="settings"
                        className="panel-button"
                    >
                        <Settings size={14} />
                        {t("droid.settings.title")}
                    </Link>

                    <Link
                        to="/catalog"
                        data-tutorial="catalog"
                        className="panel-button"
                    >
                        <LayoutGrid size={14} />
                        {t("droid.catalog.title")}
                    </Link>

                    <button
                        type="button"
                        className="panel-button panel-button--primary"
                        data-tutorial="add"
                        disabled={importing !== null}
                        onClick={() => inputRef.current?.click()}
                    >
                        <FolderPlus size={14} />
                        {t("droid.home.addApk")}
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
                    <span>
                        {android.phase === "ready"
                            ? t("droid.home.running", { name: android.name ?? android.package })
                            : `${android.step}...`}
                    </span>

                    <Link
                        to={runPath(android.package)}
                        className="panel-button"
                    >
                        <Play size={14} />
                        {t("droid.home.view")}
                    </Link>

                    <button
                        type="button"
                        className="panel-button panel-button--danger"
                        onClick={() => void run(t("droid.android.cantStop"), AndroidService.stop)}
                    >
                        <Power size={14} />
                        {t("droid.android.stop")}
                    </button>
                </div>
            )}

            {importing && (
                <div className="library-import">
                    <span>
                        {importing.progress < 1
                            ? t("droid.home.copying", { name: importing.name })
                            : t("droid.home.reading", { name: importing.name })}
                    </span>

                    <ProgressBar
                        label={t("droid.home.adding", { name: importing.name })}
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
                    <strong>{t("droid.home.emptyTitle")}</strong>
                    <span>{t("droid.home.emptyText")}</span>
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
                                placeholder={t("droid.home.search")}
                                onChange={({ target }) => setSearch(target.value)}
                            />
                        </label>

                        <Select
                            label={t("droid.home.sort")}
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
                            <StableLabel
                                icon={<RefreshCw size={14} />}
                                options={[t("droid.home.checkUpdates"), t("droid.home.checking")]}
                                current={checking ? 1 : 0}
                            />
                        </button>
                    </div>

                    {shown.length === 0 && <p className="empty-text">{t("droid.home.noMatches")}</p>}

                    <ul className="app-grid">
                        {shown.map(app => (
                            <li
                                key={app.package}
                                className="app-item"
                            >
                                <Link
                                    to={runPath(app.package)}
                                    className="app-card"
                                    title={t("droid.home.open", { name: app.name })}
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
                                        title={t("droid.home.details")}
                                        aria-label={t("droid.home.details")}
                                        onClick={() => setSelected(app.package)}
                                    >
                                        <Info size={14} />
                                    </button>

                                    <button
                                        type="button"
                                        className="panel-button panel-button--danger"
                                        title={t("droid.home.uninstall")}
                                        aria-label={t("droid.home.uninstall")}
                                        onClick={() => setRemoving(app)}
                                    >
                                        <Trash2 size={14} />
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
                title={t("droid.home.uninstallQuestion", { name: removing?.name ?? "" })}
                message={t("droid.home.uninstallMessage")}
                confirmText={t("droid.home.uninstall")}
                loadingText={t("droid.home.uninstalling")}
                loading={busy}
                onConfirm={() => removing && void uninstall(removing)}
                onCancel={() => setRemoving(null)}
            />

            {over && !importing && (
                <div className="library-drop">
                    <PackageOpen size={40} />
                    <strong>{t("droid.home.drop")}</strong>
                </div>
            )}
        </main>
    );
}
