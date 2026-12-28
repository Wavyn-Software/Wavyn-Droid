// src/routes/catalog.tsx

import { Check, RotateCcw, Search } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import PageHeader from "@wavyn/core/components/Layout/PageHeader";
import Pagination from "@wavyn/core/components/ui/Pagination";
import Select from "@wavyn/core/components/ui/Select";
import Skeleton from "@wavyn/core/components/ui/Skeleton";

import type { Route } from "./+types/catalog";
import CatalogModal from "@/components/Catalog/CatalogModal";
import DownloadList from "@/components/Catalog/DownloadList";
import AppIcon from "@/components/Library/AppIcon";
import useDownloads from "@/hooks/useDownloads";
import useLibrary from "@/hooks/useLibrary";
import { errorMessage } from "@/lib/format";
import CatalogService from "@/services/CatalogService";
import { type CatalogApp, type CatalogName, type CatalogResults, type CatalogState, isFinished } from "@/shared/Catalog";

export const meta: Route.MetaFunction = () => [{ title: "Catálogo · Wavyn - Droid" }];

/** Espera tras la última tecla antes de buscar. */
const SEARCH_MS = 200;

/** El catálogo de F-Droid: buscar aplicaciones y añadirlas a la biblioteca. */
export default function CatalogPage() {
    const { apps: library, reload } = useLibrary();
    const downloads = useDownloads(reload);

    const [text, setText] = useState("");
    const [category, setCategory] = useState("");
    const [page, setPage] = useState(1);
    const [categories, setCategories] = useState<CatalogName[]>([]);
    const [results, setResults] = useState<CatalogResults | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [selected, setSelected] = useState<CatalogApp | null>(null);
    const [state, setState] = useState<CatalogState | null>(null);
    /** Cambia cuando hay un catálogo nuevo: se vuelve a buscar. */
    const timestamp = state?.timestamp ?? null;

    const mainRef = useRef<HTMLElement>(null);

    const refresh = useCallback(async () => {
        setError(null);

        try {
            // El que ya hay, mientras se comprueba si está al día.
            setState(await CatalogService.status());
            setState(await CatalogService.refresh());
        } catch (refreshError) {
            setError(errorMessage(refreshError));
        }
    }, []);

    useEffect(() => {
        void refresh();
    }, [refresh]);

    useEffect(() => {
        if (timestamp === null) return;

        CatalogService.categories()
            .then(setCategories)
            .catch((loadError: unknown) => setError(errorMessage(loadError)));
    }, [timestamp]);

    useEffect(() => {
        if (timestamp === null) return;

        let current = true;
        const timer = window.setTimeout(() => {
            CatalogService.search(text, category, page)
                .then(found => {
                    if (current) setResults(found);
                })
                .catch((searchError: unknown) => {
                    if (current) setError(errorMessage(searchError));
                });
        }, SEARCH_MS);

        return () => {
            current = false;
            window.clearTimeout(timer);
        };
    }, [timestamp, text, category, page]);

    const owned = new Map(library?.map(app => [app.package, app]));

    return (
        <main
            ref={mainRef}
            className="home"
        >
            <PageHeader
                title="Catálogo"
                subtitle="Aplicaciones libres de F-Droid."
            />

            <DownloadList list={downloads} />

            {error && (
                <div className="android-notice android-notice--error">
                    <span>{error}</span>

                    <button
                        type="button"
                        className="panel-button"
                        onClick={() => void refresh()}
                    >
                        <RotateCcw size={14} />
                        Reintentar
                    </button>
                </div>
            )}

            {!results && !error && (
                <>
                    {timestamp === null && <p className="android-empty">Preparando el catálogo. La primera vez descarga unos 25 MB.</p>}
                    <Skeleton height={76} />
                </>
            )}

            {results && (
                <>
                    <div className="library-tools">
                        <label className="library-search">
                            <Search size={14} />

                            <input
                                type="search"
                                value={text}
                                placeholder="Buscar en el catálogo"
                                onChange={({ target }) => {
                                    setText(target.value);
                                    setPage(1);
                                }}
                            />
                        </label>

                        <Select
                            label="Categoría"
                            size="sm"
                            value={category}
                            options={[
                                { value: "", label: "Todas las categorías" },
                                ...categories.map(({ id, name }) => ({ value: id, label: name }))
                            ]}
                            onChange={value => {
                                setCategory(value);
                                setPage(1);
                            }}
                        />
                    </div>

                    {results.total === 0 && <p className="android-empty">Ninguna aplicación coincide.</p>}

                    <ul className="app-grid app-grid--wide">
                        {results.apps.map(app => (
                            <li key={app.package}>
                                <button
                                    type="button"
                                    className="app-card"
                                    onClick={() => setSelected(app)}
                                >
                                    <AppIcon sources={CatalogService.icons(app, state?.mirror ?? null)} />

                                    <span className="app-card__text">
                                        <strong>{app.name}</strong>
                                        <small>{app.summary}</small>
                                    </span>

                                    {owned.has(app.package) && (
                                        <Check
                                            size={16}
                                            className="app-card__owned"
                                            aria-label="En la biblioteca"
                                        />
                                    )}
                                </button>
                            </li>
                        ))}
                    </ul>

                    {results.pages > 1 && (
                        <Pagination
                            page={page}
                            totalPages={results.pages}
                            onChange={value => {
                                setPage(value);
                                mainRef.current?.scrollTo({ top: 0 });
                            }}
                        />
                    )}
                </>
            )}

            {selected && (
                <CatalogModal
                    // Al terminar una descarga cambia lo que se puede hacer.
                    key={`${selected.package}-${owned.get(selected.package)?.version_code}`}
                    app={selected}
                    mirror={state?.mirror ?? null}
                    owned={owned.get(selected.package)}
                    downloading={downloads.downloads.some(
                        download => download.package === selected.package && !isFinished(download)
                    )}
                    onDownload={() => void downloads.start(selected.package)}
                    onClose={() => setSelected(null)}
                />
            )}
        </main>
    );
}
