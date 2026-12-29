// src/components/Android/AndroidLauncher.tsx

import { t } from "@wavyn/core/i18n";
import { Smartphone } from "lucide-react";

import AppIcon from "@/components/Library/AppIcon";
import useLibrary from "@/hooks/useLibrary";
import LibraryService from "@/services/LibraryService";

interface Props {
    error: string | null;
    onLaunch(packageName: string): void;
}

/** El panel cuando no se ejecuta nada: las aplicaciones de la biblioteca, para abrir una. */
export default function AndroidLauncher({ error, onLaunch }: Readonly<Props>) {
    const { apps } = useLibrary();
    const sorted = [...(apps ?? [])].sort((a, b) => a.name.localeCompare(b.name));

    return (
        <div className="android-launcher">
            <header className="android-launcher__header">
                <span className="android-launcher__icon">
                    <Smartphone size={26} />
                </span>

                <h1>{t("droid.android.nothingRunning")}</h1>

                {apps && <p>{apps.length > 0 ? t("droid.android.nothingRunningText") : t("droid.android.noApps")}</p>}
            </header>

            {error && <div className="notice">{error}</div>}

            <ul className="app-grid">
                {sorted.map(app => (
                    <li key={app.package}>
                        <button
                            type="button"
                            className="app-card"
                            title={t("droid.home.open", { name: app.name })}
                            onClick={() => onLaunch(app.package)}
                        >
                            <AppIcon sources={app.icon ? [LibraryService.icon(app)] : []} />

                            <span className="app-card__text">
                                <strong>{app.name}</strong>
                                <small>{app.version_name}</small>
                            </span>
                        </button>
                    </li>
                ))}
            </ul>
        </div>
    );
}
