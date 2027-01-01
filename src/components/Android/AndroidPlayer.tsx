// src/components/Android/AndroidPlayer.tsx

import { formatNumber, t } from "@wavyn/core/i18n";
import StableLabel from "@wavyn/core/components/ui/StableLabel";
import { ArrowLeft, Play, Power, RotateCw, Smartphone, Tablet } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef } from "react";

import AndroidLauncher from "@/components/Android/AndroidLauncher";
import AndroidScreen from "@/components/Android/AndroidScreen";
import ProgressBar from "@/components/ui/ProgressBar";
import useAndroid from "@/hooks/useAndroid";
import useEscape from "@/hooks/useEscape";
import AndroidService from "@/services/AndroidService";

interface Props {
    /** Sin ella, la que se esté ejecutando. */
    package?: string;
    /** Abrirla al entrar, sin pulsar nada. */
    autoStart?: boolean;
    /** Más botones de la barra. */
    children?: ReactNode;
}

const gigabytes = (bytes: number) => formatNumber(bytes / 1e9, { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** Redondeado: es lo que tardó otras veces en este equipo. */
function timeLeft(seconds: number) {
    if (seconds < 5) return t("droid.android.leftLittle");
    if (seconds < 60) return t("droid.android.leftSeconds", { count: Math.ceil(seconds / 5) * 5 });

    return t("droid.android.leftMinutes", { count: Math.round(seconds / 60) });
}

/** Una aplicación en marcha, con sus controles. */
export default function AndroidPlayer({ package: wanted, autoStart = false, children }: Readonly<Props>) {
    const { status, run } = useAndroid();
    const startedRef = useRef(false);

    const packageName = wanted ?? (status?.phase === "off" ? null : status?.package);
    const current = packageName && status?.package === packageName ? status : null;
    const phase = current?.phase ?? "off";
    const busy = status?.phase === "starting" || status?.phase === "stopping";
    const ready = phase === "ready";
    const download = status?.download;
    const progress = status?.progress;

    useEffect(() => {
        if (!autoStart || !packageName || startedRef.current || !status || busy) return;
        startedRef.current = true;
        if (!ready) void run(t("droid.android.cantOpen"), () => AndroidService.launch(packageName));
    }, [autoStart, busy, packageName, ready, run, status]);

    const goBack = useCallback(() => void run(t("droid.android.cantGoBack"), AndroidService.back), [run]);
    useEscape(ready, goBack);

    const screen = current?.screen;
    // Sin nada que manejar, la barra sobra
    const nothing = !packageName && !busy;
    const Device = screen?.device === "tablet" ? Smartphone : Tablet;

    if (nothing && status) {
        return (
            <AndroidLauncher
                error={status.phase === "failed" ? status.error : null}
                onLaunch={app => void run(t("droid.android.cantOpen"), () => AndroidService.launch(app))}
            />
        );
    }

    return (
        <div className="android-player">
            <div className="android-bar">
                {children}

                <button
                    type="button"
                    className="panel-button"
                    disabled={!ready}
                    data-tutorial="controls"
                    title={t("droid.android.backTitle")}
                    onClick={goBack}
                >
                    <ArrowLeft size={14} />
                    {t("droid.android.back")}
                </button>

                {packageName && screen && (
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
                            <StableLabel
                                icon={<Device size={14} />}
                                options={[t("droid.android.tablet"), t("droid.android.phone")]}
                                current={screen.device === "tablet" ? 1 : 0}
                            />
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
                    data-tutorial="stop"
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
                                value={progress?.[0]}
                            />
                            {progress && (
                                <span className="android-waiting__left">
                                    {formatNumber(progress[0], { style: "percent", maximumFractionDigits: 0 })}
                                    {" · "}
                                    {timeLeft(progress[1])}
                                </span>
                            )}
                            <span>
                                {download
                                    ? t(status?.upgrading ? "droid.android.downloadedNew" : "droid.android.downloaded", {
                                          done: gigabytes(download[0]),
                                          total: gigabytes(download[1])
                                      })
                                    : t(status?.upgrading ? "droid.android.upgradeNote" : "droid.android.startNote")}
                            </span>
                        </>
                    ) : (
                        <>
                            {phase === "failed" && <div className="notice">{current?.error}</div>}

                            {packageName && (
                                <button
                                    type="button"
                                    className="panel-button panel-button--primary"
                                    disabled={!status}
                                    onClick={() =>
                                        void run(t("droid.android.cantOpen"), () => AndroidService.launch(packageName))
                                    }
                                >
                                    <StableLabel
                                        icon={<Play size={14} />}
                                        options={[t("droid.android.run"), t("error.retry")]}
                                        current={phase === "failed" ? 1 : 0}
                                    />
                                </button>
                            )}
                        </>
                    )}
                </div>
            )}
        </div>
    );
}
