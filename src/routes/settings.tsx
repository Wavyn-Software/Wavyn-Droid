// src/routes/settings.tsx

import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/settings";
import AppSettingsSection from "@/components/Settings/AppSettingsSection";

export const meta: Route.MetaFunction = () => [{ title: "Ajustes · Wavyn - Droid" }];

export default function SettingsPage() {
    return (
        <main className="home">
            <PageHeader title="Ajustes" />

            <AppSettingsSection />
        </main>
    );
}
