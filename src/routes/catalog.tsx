// src/routes/catalog.tsx

import { t } from "@wavyn/core/i18n";
import { Search } from "lucide-react";
import { useState } from "react";

import PageHeader from "@wavyn/core/components/Layout/PageHeader";
import StableLabel from "@wavyn/core/components/ui/StableLabel";

import type { Route } from "./+types/catalog";
import { TUTORIALS } from "@/lib/tutorials";
import { storePage } from "@/shared/Store";

export const meta: Route.MetaFunction = () => [{ title: `${t("droid.catalog.title")} · Wavyn - Droid` }];

/** Buscar aplicaciones en APKMirror, que se abre en esta misma ventana. */
export default function CatalogPage() {
    const [text, setText] = useState("");

    return (
        <main className="home">
            <PageHeader
                title={t("droid.catalog.title")}
                subtitle={t("droid.catalog.subtitle")}
                tutorial={TUTORIALS.catalog}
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
                        placeholder={t("droid.catalog.placeholder")}
                        autoFocus
                        onChange={({ target }) => setText(target.value)}
                    />
                </label>

                <button
                    type="submit"
                    className="panel-button panel-button--primary"
                >
                    <StableLabel
                        icon={<Search size={14} />}
                        options={[t("droid.catalog.openStore"), t("droid.catalog.search")]}
                        current={text.trim() ? 1 : 0}
                    />
                </button>
            </form>

            <p className="empty-text">{t("droid.catalog.note")}</p>
        </main>
    );
}
