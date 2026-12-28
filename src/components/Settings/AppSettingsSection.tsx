// src/components/Settings/AppSettingsSection.tsx

import { t } from "@wavyn/core/i18n";
import { useEffect, useState } from "react";

import LanguageSelect from "@wavyn/core/components/ui/LanguageSelect";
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
        get title() {
            return t("droid.settings.autoStart");
        },
        get description() {
            return t("droid.settings.autoStartDescription");
        }
    },
    {
        key: AUTO_OPEN_WINDOW,
        get title() {
            return t("droid.settings.openWindow");
        },
        get description() {
            return t("droid.settings.openWindowDescription");
        }
    },
    {
        key: CHECK_APPS,
        get title() {
            return t("droid.settings.checkApps");
        },
        get description() {
            return t("droid.settings.checkAppsDescription");
        }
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
                    title: t("droid.settings.cantLoad"),
                    message: error instanceof Error ? error.message : t("droid.settings.loadError")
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
                title: t("droid.settings.cantSave"),
                message: error instanceof Error ? error.message : t("droid.settings.saveError")
            });
        } finally {
            setSaving(null);
        }
    }

    return (
        <section className="home-section">
            <div className="home-section__header">
                <h2>{t("droid.settings.section")}</h2>
                <p>{t("droid.settings.sectionDescription")}</p>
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

                <li className="app-setting app-setting--select">
                    <span className="app-setting__text">
                        <strong>{t("language.label")}</strong>
                        <small>{t("droid.settings.languageDescription")}</small>
                    </span>
                    <LanguageSelect />
                </li>
            </ul>
        </section>
    );
}
