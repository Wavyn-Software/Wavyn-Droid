// src/routes/update.tsx

import UpdatePage from "@wavyn/core/components/Update/UpdatePage";
import { t } from "@wavyn/core/i18n";

import type { Route } from "./+types/update";
import { APP_VERSION } from "@/config/app";

export const meta: Route.MetaFunction = () => [{ title: `${t("update.title")} · Wavyn - Droid` }];

export default function Page() {
    return (
        <UpdatePage
            app="Wavyn - Droid"
            currentVersion={APP_VERSION}
        />
    );
}
