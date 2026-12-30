// src/routes/settings.tsx

import { t } from "@wavyn/core/i18n";
import ProjectLinks from "@wavyn/core/components/Update/ProjectLinks";
import UpdateLinks from "@wavyn/core/components/Update/UpdateLinks";
import useAppUpdate from "@wavyn/core/hooks/useAppUpdate";
import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/settings";
import AppSettingsSection from "@/components/Settings/AppSettingsSection";
import DiagnosticsSection from "@/components/Settings/DiagnosticsSection";
import { APP_VERSION } from "@/config/app";

export const meta: Route.MetaFunction = () => [{ title: `${t("droid.settings.title")} · Wavyn - Droid` }];

export default function SettingsPage() {
    const available = useAppUpdate();

    return (
        <main className="home">
            <PageHeader title={t("droid.settings.title")} />

            <AppSettingsSection />

            <section className="home-section">
                <div className="home-section__header">
                    <h2>{t("droid.settings.version")}</h2>
                    <p>{t("droid.settings.versionDescription")}</p>
                </div>

                <UpdateLinks
                    version={APP_VERSION}
                    available={available}
                />
            </section>

            <DiagnosticsSection />

            <section className="home-section">
                <div className="home-section__header">
                    <h2>{t("project.title")}</h2>
                    <p>{t("project.description")}</p>
                </div>

                <ProjectLinks
                    repository="Wavyn-Droid"
                    version={APP_VERSION}
                />
            </section>
        </main>
    );
}
