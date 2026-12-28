// src/routes/settings.tsx

import { Smartphone } from "lucide-react";
import { Link } from "react-router";

import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/settings";
import AppSettingsSection from "@/components/Settings/AppSettingsSection";

export const meta: Route.MetaFunction = () => [{ title: "Ajustes · Wavyn - Droid" }];

export default function SettingsPage() {
    return (
        <main className="home">
            <PageHeader title="Ajustes" />

            <Link
                to="/android"
                className="home-link"
            >
                <Smartphone size={18} />

                <span>
                    <strong>Android</strong>
                    <small>Instalar Android y los perfiles en los que se ejecutan las aplicaciones.</small>
                </span>
            </Link>

            <AppSettingsSection />
        </main>
    );
}
