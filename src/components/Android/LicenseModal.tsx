// src/components/Android/LicenseModal.tsx

import Modal from "@wavyn/core/components/ui/Modal";

import type { AndroidLicense } from "@/shared/Android";

interface Props {
    licenses: AndroidLicense[];
    onAccept: () => void;
    onClose: () => void;
}

/** Las licencias de Google de lo que se va a descargar: sin aceptarlas no se instala nada. */
export default function LicenseModal({ licenses, onAccept, onClose }: Readonly<Props>) {
    return (
        <Modal
            open
            title="Licencia del SDK de Android"
            size="lg"
            onClose={onClose}
        >
            <p className="android-license__intro">
                Android se descarga de los servidores de Google. Para instalarlo tienes que leer y aceptar sus condiciones.
            </p>

            {licenses.map(license => (
                <pre
                    key={license.id}
                    className="android-license__text"
                    // biome-ignore lint/a11y/noNoninteractiveTabindex: para desplazar el texto con el teclado
                    tabIndex={0}
                >
                    {license.text}
                </pre>
            ))}

            <div className="android-actions android-actions--end">
                <button
                    type="button"
                    className="panel-button"
                    onClick={onClose}
                >
                    Cancelar
                </button>

                <button
                    type="button"
                    className="panel-button panel-button--primary"
                    onClick={onAccept}
                >
                    Aceptar e instalar
                </button>
            </div>
        </Modal>
    );
}
