// src/components/Android/ProfileForm.tsx

import { Plus } from "lucide-react";
import { type FormEvent, useState } from "react";

import { NumberField, PanelField, TextField } from "@wavyn/core/components/Panel/Fields";
import PanelSection from "@wavyn/core/components/Panel/PanelSection";
import Select from "@wavyn/core/components/ui/Select";

import type useAndroid from "@/hooks/useAndroid";
import AndroidService from "@/services/AndroidService";
import { describeImage } from "@/shared/Android";

const SCREENS = [
    { value: "portrait", label: "Vertical · 720 × 1280", width: 720, height: 1280, density: 320 },
    { value: "landscape", label: "Horizontal · 1280 × 720", width: 1280, height: 720, density: 320 },
    { value: "portrait-hd", label: "Vertical · 1080 × 1920", width: 1080, height: 1920, density: 420 },
    { value: "landscape-hd", label: "Horizontal · 1920 × 1080", width: 1920, height: 1080, density: 420 }
];

/** Un perfil nuevo, con los límites más bajos por defecto: el equipo también está emitiendo. */
export default function ProfileForm({ android }: Readonly<{ android: ReturnType<typeof useAndroid> }>) {
    const { catalog, run } = android;

    const [name, setName] = useState("");
    const [selected, setSelected] = useState<string | null>(null);
    const [screen, setScreen] = useState(SCREENS[0].value);
    const [ram, setRam] = useState(2048);
    const [cores, setCores] = useState(2);
    const [saving, setSaving] = useState(false);

    const installed = catalog?.images.filter(image => image.installed) ?? [];
    const image = installed.find(({ path }) => path === selected) ?? installed[0];

    if (!image) return null;

    async function submit(event: FormEvent) {
        event.preventDefault();
        setSaving(true);

        const { width, height, density } = SCREENS.find(({ value }) => value === screen) ?? SCREENS[0];
        const created = await run("No se pudo crear el perfil", () =>
            AndroidService.createProfile({ name, image: image.path, width, height, density, ram_mb: ram, cores })
        );

        if (created) setName("");
        setSaving(false);
    }

    return (
        <PanelSection
            title="Nuevo perfil"
            description="Un Android independiente, con sus aplicaciones y sus datos."
        >
            <form onSubmit={event => void submit(event)}>
                <div className="android-form">
                    <TextField
                        label="Nombre"
                        value={name}
                        placeholder="Juegos"
                        onChange={setName}
                    />

                    <PanelField label="Android">
                        <Select
                            label="Versión de Android"
                            value={image.path}
                            options={installed.map(({ path }) => ({ value: path, label: describeImage(path) }))}
                            onChange={setSelected}
                        />
                    </PanelField>

                    <PanelField label="Pantalla">
                        <Select
                            label="Pantalla"
                            value={screen}
                            options={SCREENS.map(({ value, label }) => ({ value, label }))}
                            onChange={setScreen}
                        />
                    </PanelField>

                    <NumberField
                        label="Memoria"
                        unit="MB"
                        value={ram}
                        min={1536}
                        max={8192}
                        step={256}
                        onChange={setRam}
                    />

                    <NumberField
                        label="Núcleos"
                        value={cores}
                        min={1}
                        max={8}
                        onChange={setCores}
                    />
                </div>

                <div className="android-actions">
                    <button
                        type="submit"
                        className="panel-button panel-button--primary"
                        disabled={saving || !name.trim()}
                    >
                        <Plus size={14} />
                        Crear perfil
                    </button>
                </div>
            </form>
        </PanelSection>
    );
}
