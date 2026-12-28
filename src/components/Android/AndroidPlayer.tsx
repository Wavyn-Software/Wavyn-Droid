// src/components/Android/AndroidPlayer.tsx

import { ArrowLeft, Play, Power, RotateCw, Smartphone, Tablet } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";

import AndroidScreen from "@/components/Android/AndroidScreen";
import ProgressBar from "@/components/ui/ProgressBar";
import useAndroid from "@/hooks/useAndroid";
import AndroidService from "@/services/AndroidService";

interface Props {
    package: string;
    /** Abrirla al entrar, sin pulsar nada. */
    autoStart?: boolean;
    /** Más botones de la barra. */
    children?: ReactNode;
}

/** Una aplicación en marcha, con sus controles. */
export default function AndroidPlayer({ package: packageName, autoStart = false, children }: Readonly<Props>) {
    const { status, run } = useAndroid();
    const startedRef = useRef(false);

    const current = status?.package === packageName ? status : null;
    const phase = current?.phase ?? "off";
    const busy = status?.phase === "starting" || status?.phase === "stopping";
    const ready = phase === "ready";

    const open = () => run("No se pudo abrir", () => AndroidService.launch(packageName));

    useEffect(() => {
        if (!autoStart || startedRef.current || !status || busy) return;
        startedRef.current = true;
        if (!ready) void run("No se pudo abrir", () => AndroidService.launch(packageName));
    }, [autoStart, busy, packageName, ready, run, status]);

    const screen = current?.screen;
    const Device = screen?.device === "tablet" ? Smartphone : Tablet;

    return (
        <div className="android-player">
            <div className="android-bar">
                {children}

                <button
                    type="button"
                    className="panel-button"
                    disabled={!ready}
                    title="Botón «Atrás» de Android"
                    onClick={() => void run("No se pudo volver", AndroidService.back)}
                >
                    <ArrowLeft size={14} />
                    Atrás
                </button>

                {screen && (
                    <>
                        <button
                            type="button"
                            className="panel-button"
                            disabled={!ready}
                            title={screen.device === "tablet" ? "Cambiar a móvil" : "Cambiar a tableta"}
                            onClick={() =>
                                void run("No se pudo cambiar", () =>
                                    AndroidService.setScreen(packageName, {
                                        ...screen,
                                        device: screen.device === "tablet" ? "phone" : "tablet"
                                    })
                                )
                            }
                        >
                            <Device size={14} />
                            {screen.device === "tablet" ? "Móvil" : "Tableta"}
                        </button>

                        <button
                            type="button"
                            className="panel-button"
                            disabled={!ready}
                            onClick={() =>
                                void run("No se pudo girar", () =>
                                    AndroidService.setScreen(packageName, { ...screen, landscape: !screen.landscape })
                                )
                            }
                        >
                            <RotateCw size={14} />
                            Girar
                        </button>
                    </>
                )}

                <button
                    type="button"
                    className="panel-button panel-button--danger"
                    disabled={!ready}
                    title="Cierra la aplicación y libera la memoria"
                    onClick={() => void run("No se pudo apagar", AndroidService.stop)}
                >
                    <Power size={14} />
                    Apagar
                </button>
            </div>

            {ready && current?.password ? (
                <AndroidScreen
                    status={current}
                    password={current.password}
                />
            ) : (
                <div className="android-waiting">
                    {busy ? (
                        <>
                            <strong>{status?.step}...</strong>
                            <ProgressBar label={status?.step ?? ""} />
                            <span>Tarda algo más de medio minuto. Después, las aplicaciones se abren en segundos.</span>
                        </>
                    ) : (
                        <>
                            {phase === "failed" && <div className="notice">{current?.error}</div>}

                            <button
                                type="button"
                                className="panel-button panel-button--primary"
                                disabled={!status}
                                onClick={() => void open()}
                            >
                                <Play size={14} />
                                {phase === "failed" ? "Volver a intentarlo" : "Ejecutar"}
                            </button>
                        </>
                    )}
                </div>
            )}
        </div>
    );
}
