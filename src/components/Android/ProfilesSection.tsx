// src/components/Android/ProfilesSection.tsx

import { LoaderCircle, Play, Square, Trash2 } from "lucide-react";

import PanelSection from "@wavyn/core/components/Panel/PanelSection";
import ConfirmButton from "@wavyn/core/components/ui/ConfirmButton";
import Skeleton from "@wavyn/core/components/ui/Skeleton";

import type useAndroid from "@/hooks/useAndroid";
import AndroidService from "@/services/AndroidService";
import { type AndroidProfile, describeImage } from "@/shared/Android";

const PHASES = { starting: "Arrancando", running: "En marcha", stopping: "Cerrando" };

/** Lo que gasta el emulador además de la memoria de Android, más un margen para el resto del equipo. */
const MEMORY_MARGIN_MB = 1024;

const gigabytes = (mb: number) => `${(mb / 1024).toLocaleString("es-ES", { maximumFractionDigits: 1 })} GB`;

/** Los perfiles, para abrirlos y cerrarlos. Solo puede haber uno abierto a la vez. */
export default function ProfilesSection({ android }: Readonly<{ android: ReturnType<typeof useAndroid> }>) {
    const { status, run, installing } = android;

    const open = status?.profiles.some(({ phase }) => phase !== null) ?? false;

    function row(profile: AndroidProfile) {
        const { id, name, phase, error } = profile;
        const lowMemory = status !== null && !open && status.memory.free < profile.ram_mb + MEMORY_MARGIN_MB;

        return (
            <li
                key={id}
                className="android-profile"
            >
                <div className="android-profile__text">
                    <strong>{name}</strong>
                    <small>
                        {describeImage(profile.image)} · {profile.width} × {profile.height} · {gigabytes(profile.ram_mb)}
                    </small>

                    {error && <small className="android-profile__error">{error}</small>}
                    {lowMemory && (
                        <small className="android-profile__warning">
                            Queda poca memoria libre ({gigabytes(status.memory.free)}): cierra programas antes de abrirlo.
                        </small>
                    )}
                </div>

                {phase && <span className={`android-phase android-phase--${phase}`}>{PHASES[phase]}</span>}

                {phase ? (
                    <button
                        type="button"
                        className="panel-button"
                        disabled={phase === "stopping"}
                        onClick={() => void run("No se pudo cerrar", () => AndroidService.stop(id))}
                    >
                        {phase === "stopping" ? <LoaderCircle size={14} /> : <Square size={14} />}
                        Cerrar
                    </button>
                ) : (
                    <button
                        type="button"
                        className="panel-button panel-button--primary"
                        disabled={open || installing}
                        onClick={() => void run("No se pudo abrir", () => AndroidService.start(id))}
                    >
                        <Play size={14} />
                        Abrir
                    </button>
                )}

                <ConfirmButton
                    className="panel-button panel-button--icon panel-button--danger"
                    title="Borrar el perfil"
                    message={`¿Borrar «${name}» con sus aplicaciones y sus datos?`}
                    disabled={phase !== null}
                    onConfirm={() => void run("No se pudo borrar", () => AndroidService.deleteProfile(id))}
                >
                    <Trash2 size={14} />
                </ConfirmButton>
            </li>
        );
    }

    return (
        <PanelSection
            title="Perfiles"
            description={
                status ? `Memoria libre: ${gigabytes(status.memory.free)} de ${gigabytes(status.memory.total)}.` : undefined
            }
        >
            {!status && <Skeleton height={56} />}

            {status?.profiles.length === 0 && (
                <p className="android-empty">Todavía no hay ninguno. Instala un Android y crea el primero.</p>
            )}

            {status && status.profiles.length > 0 && <ul className="android-profiles">{status.profiles.map(row)}</ul>}
        </PanelSection>
    );
}
