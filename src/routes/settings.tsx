// src/routes/settings.tsx

import { t } from "@wavyn/core/i18n";
import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/settings";
import AppSettingsSection from "@/components/Settings/AppSettingsSection";
import DiagnosticsSection from "@/components/Settings/DiagnosticsSection";

export const meta: Route.MetaFunction = () => [{ title: `${t("droid.settings.title")} · Wavyn - Droid` }];

export default function SettingsPage() {
    return (
        <main className="home">
            <PageHeader title={t("droid.settings.title")} />

            <AppSettingsSection />

            <DiagnosticsSection />
        </main>
    );
}
