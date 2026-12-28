// src/routes/catalog.tsx

import { Search } from "lucide-react";
import { useState } from "react";

import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/catalog";
import { storePage } from "@/shared/Store";

export const meta: Route.MetaFunction = () => [{ title: "Catálogo · Wavyn - Droid" }];

/** Buscar aplicaciones en APKMirror, que se abre en esta misma ventana. */
export default function CatalogPage() {
    const [text, setText] = useState("");

    return (
        <main className="home">
            <PageHeader
                title="Catálogo"
                subtitle="Busca una aplicación en APKMirror y pulsa «Descargar para Wavyn»."
            />

            <form
                className="library-tools"
                onSubmit={event => {
                    event.preventDefault();
                    window.location.assign(storePage(text.trim()));
                }}
            >
                <label className="library-search">
                    <Search size={14} />

                    <input
                        type="search"
                        value={text}
                        placeholder="Nombre de la aplicación o su enlace"
                        autoFocus
                        onChange={({ target }) => setText(target.value)}
                    />
                </label>

                <button
                    type="submit"
                    className="panel-button panel-button--primary"
                >
                    <Search size={14} />
                    {text.trim() ? "Buscar" : "Abrir APKMirror"}
                </button>
            </form>

            <p className="empty-text">Al terminar la descarga vuelves solo a tu biblioteca.</p>
        </main>
    );
}
