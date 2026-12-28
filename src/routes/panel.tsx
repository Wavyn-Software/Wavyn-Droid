// src/routes/panel.tsx

import { useSearchParams } from "react-router";

import AndroidPlayer from "@/components/Android/AndroidPlayer";

/** Una aplicación para un panel de OBS: se maneja igual que en Wavyn. No se abre sola al arrancar OBS. */
export default function PanelPage() {
    const [params] = useSearchParams();
    const packageName = params.get("app") ?? "";
    return (
        <main className="android-page android-page--panel">
            <AndroidPlayer
                key={packageName}
                package={packageName}
            />
        </main>
    );
}
