// src/components/Android/AndroidPlayer.tsx

import { formatNumber, t } from "@wavyn/core/i18n";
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

const gigabytes = (bytes: number) => formatNumber(bytes / 1e9, { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** Una aplicación en marcha, con sus controles. */
export default function AndroidPlayer({ package: packageName, autoStart = false, children }: Readonly<Props>) {
    const { status, run } = useAndroid();
    const startedRef = useRef(false);

    const current = status?.package === packageName ? status : null;
    const phase = current?.phase ?? "off";
    const busy = status?.phase === "starting" || status?.phase === "stopping";
    const ready = phase === "ready";
    const download = status?.download;

    const open = () => run(t("droid.android.cantOpen"), () => AndroidService.launch(packageName));

    useEffect(() => {
        if (!autoStart || startedRef.current || !status || busy) return;
        startedRef.current = true;
        if (!ready) void run(t("droid.android.cantOpen"), () => AndroidService.launch(packageName));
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
                    title={t("droid.android.backTitle")}
                    onClick={() => void run(t("droid.android.cantGoBack"), AndroidService.back)}
                >
                    <ArrowLeft size={14} />
                    {t("droid.android.back")}
                </button>

                {screen && (
                    <>
                        <button
                            type="button"
                            className="panel-button"
                            disabled={!ready}
                            title={screen.device === "tablet" ? t("droid.android.toPhone") : t("droid.android.toTablet")}
                            onClick={() =>
                                void run(t("droid.android.cantChange"), () =>
                                    AndroidService.setScreen(packageName, {
                                        ...screen,
                                        device: screen.device === "tablet" ? "phone" : "tablet"
                                    })
                                )
                            }
                        >
                            <Device size={14} />
                            {screen.device === "tablet" ? t("droid.android.phone") : t("droid.android.tablet")}
                        </button>

                        <button
                            type="button"
                            className="panel-button"
                            disabled={!ready}
                            onClick={() =>
                                void run(t("droid.android.cantRotate"), () =>
                                    AndroidService.setScreen(packageName, { ...screen, landscape: !screen.landscape })
                                )
                            }
                        >
                            <RotateCw size={14} />
                            {t("droid.android.rotate")}
                        </button>
                    </>
                )}

                <button
                    type="button"
                    className="panel-button panel-button--danger"
                    disabled={!ready && phase !== "starting"}
                    title={t("droid.android.stopTitle")}
                    onClick={() => void run(t("droid.android.cantStop"), AndroidService.stop)}
                >
                    <Power size={14} />
                    {t("droid.android.stop")}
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
                            <ProgressBar
                                label={status?.step ?? ""}
                                value={download ? download[0] / download[1] : undefined}
                            />
                            <span>
                                {download
                                    ? t("droid.android.downloaded", {
                                          done: gigabytes(download[0]),
                                          total: gigabytes(download[1])
                                      })
                                    : t("droid.android.startNote")}
                            </span>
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
                                {phase === "failed" ? t("error.retry") : t("droid.android.run")}
                            </button>
                        </>
                    )}
                </div>
            )}
        </div>
    );
}
