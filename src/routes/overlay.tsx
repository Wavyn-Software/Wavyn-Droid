// src/routes/overlay.tsx

import AndroidScreen from "@/components/Android/AndroidScreen";
import useAndroid from "@/hooks/useAndroid";

/** La aplicación abierta, para una fuente de OBS: solo su imagen, sin fondo. Si no hay ninguna, no se ve nada. */
export default function OverlayPage() {
    const { status } = useAndroid();
    const shown = status?.phase === "ready" && status.password;

    return (
        <main className="android-page android-page--overlay">
            {shown && (
                <AndroidScreen
                    status={status}
                    password={shown}
                    viewOnly
                />
            )}
        </main>
    );
}
