// src/routes/home.tsx

import { Link } from "react-router";

import AppSettingsSection from "@/components/Settings/AppSettingsSection";
import { APP_VERSION } from "@/config/app";

/** El inicio: por ahora, la versión y los ajustes de la aplicación. */
export default function HomePage() {
    return (
        <main className="home">
            <header className="home-header">
                <div className="home-header__title">
                    <img
                        src="/icon.png"
                        alt=""
                    />

                    <div>
                        <h1>Wavyn - Droid</h1>
                        <p>Aplicación de escritorio de Wavyn.</p>
                    </div>
                </div>

                <Link
                    to="/update"
                    className="home-header__version"
                    title="Buscar actualizaciones"
                >
                    v{APP_VERSION}
                </Link>
            </header>

            <AppSettingsSection />
        </main>
    );
}
