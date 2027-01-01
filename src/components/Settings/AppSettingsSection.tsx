// src/components/Settings/AppSettingsSection.tsx

import { t } from "@wavyn/core/i18n";
import { useEffect, useState } from "react";

import LanguageSelect from "@wavyn/core/components/ui/LanguageSelect";
import { useToast } from "@wavyn/core/toast/ToastContext";
import { apiRequest } from "@wavyn/core/lib/api";

/** Los ajustes de la aplicación, guardados en el equipo (/api/settings, desktop/src/server/api.rs). */
const AUTO_START = "application.auto_start";
const AUTO_DOWNLOAD = "application.auto_download_updates";
const UPDATE_ON_START = "application.update_on_start";
const SEND_ERRORS = "application.send_errors";
const CHECK_APPS = "library.check_updates";

type SettingKey = typeof AUTO_START | typeof AUTO_DOWNLOAD | typeof UPDATE_ON_START | typeof CHECK_APPS | typeof SEND_ERRORS;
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
        key: AUTO_DOWNLOAD,
        get title() {
            return t("update.autoDownload");
        },
        get description() {
            return t("update.autoDownloadDescription");
        }
    },
    {
        key: UPDATE_ON_START,
        get title() {
            return t("update.updateOnStart");
        },
        get description() {
            return t("update.updateOnStartDescription");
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
    },
    {
        key: SEND_ERRORS,
        get title() {
            return t("settings.sendErrors");
        },
        get description() {
            return t("settings.sendErrorsDescription");
        }
    }
];

/** Iniciar con Windows, las actualizaciones de la aplicación y buscar versiones nuevas de las de la biblioteca. */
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
                    [AUTO_DOWNLOAD]: isOn(AUTO_DOWNLOAD),
                    [UPDATE_ON_START]: isOn(UPDATE_ON_START),
                    [CHECK_APPS]: isOn(CHECK_APPS),
                    [SEND_ERRORS]: isOn(SEND_ERRORS)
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
