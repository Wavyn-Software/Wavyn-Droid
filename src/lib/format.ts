// src/lib/format.ts

import { formatDate, formatNumber } from "@wavyn/core/i18n";

export const errorMessage = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** 1234567 → «1,2 MB». */
export function fileSize(bytes: number) {
    const [divisor, unit] = bytes >= 1e9 ? [1e9, "GB"] : bytes >= 1e6 ? [1e6, "MB"] : [1e3, "kB"];

    return `${formatNumber(bytes / divisor, { maximumFractionDigits: 1 })} ${unit}`;
}

export const dateTime = (ms: number) => formatDate(new Date(ms), { dateStyle: "medium", timeStyle: "short" });

/** Para buscar sin tildes ni mayúsculas. */
export const searchText = (text: string) =>
    text
        .normalize("NFD")
        .replace(/\p{Diacritic}/gu, "")
        .toLowerCase();
