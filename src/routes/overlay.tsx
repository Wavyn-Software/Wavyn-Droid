// src/routes/overlay.tsx

import { useSearchParams } from "react-router";

import AndroidScreen from "@/components/Android/AndroidScreen";
import useAndroid from "@/hooks/useAndroid";

/** Una aplicación para una fuente de OBS: solo su imagen, sin fondo. Mientras no está abierta no se ve nada. */
export default function OverlayPage() {
    const [params] = useSearchParams();
    const packageName = params.get("app") ?? "";
    const { status } = useAndroid();
    const shown = status?.phase === "ready" && status.package === packageName && status.password;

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
