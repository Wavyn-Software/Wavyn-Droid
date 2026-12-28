// src/components/Android/InstallSection.tsx

import { Download, RotateCcw, X } from "lucide-react";
import { useState } from "react";

import { PanelField } from "@wavyn/core/components/Panel/Fields";
import PanelSection from "@wavyn/core/components/Panel/PanelSection";
import Select from "@wavyn/core/components/ui/Select";
import Skeleton from "@wavyn/core/components/ui/Skeleton";

import LicenseModal from "@/components/Android/LicenseModal";
import ProgressBar from "@/components/ui/ProgressBar";
import type useAndroid from "@/hooks/useAndroid";
import AndroidService from "@/services/AndroidService";
import { ANDROID_KINDS, type AndroidKind, androidVersion, describeImage } from "@/shared/Android";

const KIND_OPTIONS = (Object.keys(ANDROID_KINDS) as AndroidKind[]).map(value => ({ value, ...ANDROID_KINDS[value] }));

const DEFAULT_API = 34;

const gigabytes = (bytes: number) => `${(bytes / 1e9).toLocaleString("es-ES", { maximumFractionDigits: 1 })} GB`;

/** Descargar Android: se elige el tipo y la versión, y se instala con el emulador si aún no está. */
export default function InstallSection({ android }: Readonly<{ android: ReturnType<typeof useAndroid> }>) {
    const { status, catalog, catalogError, installing, loadCatalog, run } = android;

    const [kind, setKind] = useState<AndroidKind>("standard");
    const [api, setApi] = useState(DEFAULT_API);
    const [accepting, setAccepting] = useState(false);

    const versions = catalog?.images.filter(image => image.kind === kind) ?? [];
    const image = versions.find(candidate => candidate.api === api) ?? versions[0];
    const licenses =
        image && catalog ? image.licenses.map(id => catalog.licenses[id]).filter(license => license !== undefined) : [];
    const install = status?.install;

    function accept() {
        if (!image) return;

        setAccepting(false);
        void run("No se pudo instalar Android", () =>
            AndroidService.install(image.path, Object.fromEntries(licenses.map(({ id, hash }) => [id, hash])))
        );
    }

    return (
        <PanelSection
            title="Instalar Android"
            description="El emulador oficial de Google, sin Android Studio."
        >
            {catalogError && !catalog && (
                <div className="android-notice android-notice--error">
                    <span>{catalogError}</span>

                    <button
                        type="button"
                        className="panel-button"
                        onClick={() => void loadCatalog()}
                    >
                        <RotateCcw size={14} />
                        Reintentar
                    </button>
                </div>
            )}

            {!catalog && !catalogError && <Skeleton height={64} />}

            {image && (
                <div className="android-form">
                    <PanelField label="Tipo">
                        <Select
                            label="Tipo de Android"
                            value={kind}
                            options={KIND_OPTIONS}
                            disabled={installing}
                            onChange={setKind}
                        />
                    </PanelField>

                    <PanelField label="Versión">
                        <Select
                            label="Versión de Android"
                            value={image.api}
                            options={versions.map(version => ({
                                value: version.api,
                                label: androidVersion(version.api),
                                tag: version.installed ? "Instalada" : undefined
                            }))}
                            disabled={installing}
                            onChange={setApi}
                        />
                    </PanelField>
                </div>
            )}

            {installing && install && (
                <div className="android-progress">
                    <div className="android-progress__label">
                        <span>
                            {install.status === "unpacking" ? "Descomprimiendo" : "Descargando"}{" "}
                            {install.package?.startsWith("system-images") ? describeImage(install.package) : "el emulador"}...
                        </span>

                        <span>
                            {gigabytes(install.downloaded)} / {gigabytes(install.total)}
                        </span>
                    </div>

                    <ProgressBar
                        label="Instalación de Android"
                        value={install.total ? install.downloaded / install.total : 0}
                    />
                </div>
            )}

            {install?.status === "error" && <div className="android-notice android-notice--error">{install.error}</div>}

            <div className="android-actions">
                {installing ? (
                    <button
                        type="button"
                        className="panel-button"
                        onClick={() => void run("No se pudo cancelar", AndroidService.cancelInstall)}
                    >
                        <X size={14} />
                        Cancelar
                    </button>
                ) : (
                    image && (
                        <button
                            type="button"
                            className="panel-button panel-button--primary"
                            disabled={image.download === 0}
                            onClick={() => setAccepting(true)}
                        >
                            <Download size={14} />
                            {image.download === 0 ? "Ya está instalada" : `Instalar (descarga de ${gigabytes(image.download)})`}
                        </button>
                    )
                )}
            </div>

            {accepting && (
                <LicenseModal
                    licenses={licenses}
                    onAccept={accept}
                    onClose={() => setAccepting(false)}
                />
            )}
        </PanelSection>
    );
}
