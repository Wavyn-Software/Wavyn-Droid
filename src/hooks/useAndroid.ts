// src/hooks/useAndroid.ts

import { useCallback, useEffect, useState } from "react";

import { useToast } from "@wavyn/core/toast/ToastContext";

import { errorMessage } from "@/lib/format";
import AndroidService from "@/services/AndroidService";
import type { AndroidStatus } from "@/shared/Android";

const EVERY = 1000;

/** Cómo está Android, al día en todas las páginas que lo muestran a la vez. */
export default function useAndroid() {
    const toast = useToast();
    const [status, setStatus] = useState<AndroidStatus | null>(null);

    const refresh = useCallback(async () => {
        try {
            setStatus(await AndroidService.status());
        } catch {
            // Wavyn se ha cerrado: cuando vuelva, sigue.
            setStatus(null);
        }
    }, []);

    useEffect(() => {
        let timer: number | undefined;
        let active = true;

        async function next() {
            await refresh();
            if (active) timer = window.setTimeout(() => void next(), EVERY);
        }

        void next();

        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [refresh]);

    const run = useCallback(
        async (title: string, action: () => Promise<unknown>) => {
            try {
                await action();
            } catch (error) {
                toast.error({ title, message: errorMessage(error) });
            }

            await refresh();
        },
        [refresh, toast]
    );

    return { status, run };
}
