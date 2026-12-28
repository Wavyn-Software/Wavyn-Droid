// src/components/Settings/AppSettingsSection.tsx

import { useEffect, useState } from "react";

import { useToast } from "@wavyn/core/toast/ToastContext";
import { apiRequest } from "@wavyn/core/lib/api";

/** Los ajustes de la aplicación, guardados en el equipo (/api/settings, desktop/src/server/api.rs). */
const AUTO_START = "application.auto_start";
const AUTO_OPEN_WINDOW = "application.auto_open_browser";
const CHECK_APPS = "library.check_updates";

type SettingKey = typeof AUTO_START | typeof AUTO_OPEN_WINDOW | typeof CHECK_APPS;
type AppSettings = Record<SettingKey, boolean>;

const OPTIONS: { key: SettingKey; title: string; description: string }[] = [
    {
        key: AUTO_START,
        title: "Iniciar con Windows",
        description: "Inicia automáticamente la aplicación cuando se inicia Windows."
    },
    {
        key: AUTO_OPEN_WINDOW,
        title: "Abrir la ventana al iniciar",
        description: "Abre automáticamente la ventana de la aplicación al iniciar; si no, se queda en la bandeja."
    },
    {
        key: CHECK_APPS,
        title: "Buscar versiones nuevas de las aplicaciones",
        description: "Cada 12 horas, de las que descargaste en APKMirror. Te avisa en la biblioteca."
    }
];

/** Iniciar con Windows, abrir la ventana al iniciar y buscar versiones nuevas. */
export default function AppSettingsSection() {
    const toast = useToast();

    const [settings, setSettings] = useState<AppSettings | null>(null);
    const [saving, setSaving] = useState<SettingKey | null>(null);

    useEffect(() => {
        apiRequest<{ key: string; value: string }[]>("/api/settings")
            .then(list => {
                const isOn = (key: SettingKey) => list.some(setting => setting.key === key && setting.value === "true");

                setSettings({
                    [AUTO_START]: isOn(AUTO_START),
                    [AUTO_OPEN_WINDOW]: isOn(AUTO_OPEN_WINDOW),
                    [CHECK_APPS]: isOn(CHECK_APPS)
                });
            })
            .catch((error: unknown) => {
                toast.error({
                    title: "No se pudieron cargar los ajustes",
                    message: error instanceof Error ? error.message : "Error al cargar los ajustes."
                });
            });
    }, [toast]);

    async function change(key: SettingKey, value: boolean) {
        setSaving(key);

        try {
            await apiRequest("/api/settings", { method: "PUT", body: { key, value: String(value) } });
            setSettings(current => current && { ...current, [key]: value });
        } catch (error) {
            toast.error({
                title: "No se pudo guardar el ajuste",
                message: error instanceof Error ? error.message : "Error al guardar el ajuste."
            });
        } finally {
            setSaving(null);
        }
    }

    return (
        <section className="home-section">
            <div className="home-section__header">
                <h2>Aplicación</h2>
                <p>Se guardan en este equipo.</p>
            </div>

            <ul className="app-settings">
                {OPTIONS.map(({ key, title, description }) => {
                    const disabled = settings === null || saving !== null;

                    return (
                        <li
                            key={key}
                            className="app-setting"
                        >
                            <label className={`panel-switch ${disabled ? "panel-switch--disabled" : ""}`}>
                                <input
                                    type="checkbox"
                                    role="switch"
                                    checked={settings?.[key] ?? false}
                                    disabled={disabled}
                                    onChange={({ target }) => void change(key, target.checked)}
                                />
                                <span className="panel-switch__track" />

                                <span className="app-setting__text">
                                    <strong>{title}</strong>
                                    <small>{description}</small>
                                </span>
                            </label>
                        </li>
                    );
                })}
            </ul>
        </section>
    );
}
