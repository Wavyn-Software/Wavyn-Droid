// src/components/Android/AndroidScreen.tsx

import type RFB from "@novnc/novnc";
import { useEffect, useRef, useState } from "react";

import AndroidService from "@/services/AndroidService";
import type { AndroidStatus } from "@/shared/Android";

const RETRY = 1000;

interface Props {
    status: AndroidStatus;
    password: string;
    /** Solo mirar: sin ratón ni teclado. */
    viewOnly?: boolean;
}

/**
 * La pantalla de Android, tan grande como quepa. La máquina virtual da un cuadrado con ella en el centro
 * (desktop/src/server/android/screen.rs): lo de alrededor queda fuera.
 */
export default function AndroidScreen({ status, password, viewOnly = false }: Readonly<Props>) {
    const areaRef = useRef<HTMLDivElement>(null);
    const targetRef = useRef<HTMLDivElement>(null);
    const [area, setArea] = useState({ width: 0, height: 0 });
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        const element = areaRef.current;

        if (!element) return;

        const observer = new ResizeObserver(([entry]) => {
            if (entry) setArea({ width: entry.contentRect.width, height: entry.contentRect.height });
        });

        observer.observe(element);

        return () => observer.disconnect();
    }, []);

    useEffect(() => {
        const target = targetRef.current;
        let rfb: RFB | undefined;
        let timer: number | undefined;
        let active = true;

        // Aquí y no arriba: solo funciona en el navegador, y la página también se genera sin él.
        void import("@novnc/novnc").then(({ default: Client }) => {
            if (!active || !target) return;

            rfb = new Client(target, AndroidService.screenUrl(), { credentials: { username: "", password, target: "" } });
            rfb.scaleViewport = true;
            rfb.viewOnly = viewOnly;
            rfb.background = "transparent";
            // Va por este mismo equipo: sin perder calidad para ahorrar datos.
            rfb.qualityLevel = 9;
            rfb.addEventListener("disconnect", () => {
                if (active) timer = window.setTimeout(() => setAttempt(count => count + 1), RETRY);
            });
        });

        return () => {
            active = false;
            window.clearTimeout(timer);
            rfb?.disconnect();
        };
    }, [password, viewOnly, attempt]);

    const [width, height] = status.size;
    const scale = Math.min(area.width / width, area.height / height);
    const side = status.side * scale;

    return (
        <div
            ref={areaRef}
            className="android-area"
        >
            <div
                className="android-screen"
                style={{ width: width * scale, height: height * scale }}
            >
                <div
                    ref={targetRef}
                    className="android-screen__square"
                    style={{ width: side, height: side, left: (width * scale - side) / 2, top: (height * scale - side) / 2 }}
                />
            </div>
        </div>
    );
}
