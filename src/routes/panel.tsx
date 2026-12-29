// src/routes/panel.tsx

import AndroidPlayer from "@/components/Android/AndroidPlayer";

/** La aplicación abierta, para un panel de OBS: se maneja igual que en Wavyn. No se abre sola al arrancar OBS. */
export default function PanelPage() {
    return (
        <main className="android-page android-page--panel">
            <AndroidPlayer />
        </main>
    );
}
