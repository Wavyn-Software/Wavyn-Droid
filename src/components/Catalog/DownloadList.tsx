// src/components/Catalog/DownloadList.tsx

import { X } from "lucide-react";

import ProgressBar from "@/components/ui/ProgressBar";
import type useDownloads from "@/hooks/useDownloads";
import { fileSize } from "@/lib/format";
import { type AppDownload, isFinished } from "@/shared/Catalog";

function describe({ status, downloaded, total, error }: AppDownload) {
    if (status === "waiting") return "En cola";
    if (status === "importing") return "Añadiendo a la biblioteca...";
    if (status === "error") return error;

    return `${fileSize(downloaded)} de ${fileSize(total)}`;
}

/** Las descargas en marcha y las que han fallado. Las terminadas ya están en la biblioteca. */
export default function DownloadList({ list }: Readonly<{ list: ReturnType<typeof useDownloads> }>) {
    const shown = list.downloads.filter(({ status }) => status !== "done");

    if (shown.length === 0) return null;

    return (
        <ul className="download-list">
            {shown.map(download => (
                <li key={download.package}>
                    <div className="download-list__text">
                        <strong>
                            {download.name} {download.version_name}
                        </strong>
                        <small className={download.status === "error" ? "download-list__error" : undefined}>
                            {describe(download)}
                        </small>

                        {download.status === "downloading" && (
                            <ProgressBar
                                label={`Descargando ${download.name}`}
                                value={download.downloaded / download.total}
                            />
                        )}
                    </div>

                    {download.status !== "importing" && (
                        <button
                            type="button"
                            className="panel-button panel-button--icon"
                            title={isFinished(download) ? "Quitar" : "Cancelar"}
                            aria-label={isFinished(download) ? "Quitar" : "Cancelar"}
                            onClick={() => void list.cancel(download.package)}
                        >
                            <X size={14} />
                        </button>
                    )}
                </li>
            ))}
        </ul>
    );
}
