// src/routes/android.tsx

import PageHeader from "@wavyn/core/components/Layout/PageHeader";

import type { Route } from "./+types/android";
import InstallSection from "@/components/Android/InstallSection";
import ProfileForm from "@/components/Android/ProfileForm";
import ProfilesSection from "@/components/Android/ProfilesSection";
import useAndroid from "@/hooks/useAndroid";

export const meta: Route.MetaFunction = () => [{ title: "Android · Wavyn - Droid" }];

export default function AndroidPage() {
    const android = useAndroid();

    return (
        <main className="home">
            <PageHeader
                title="Android"
                subtitle="Los perfiles en los que se ejecutan las aplicaciones."
            />

            <ProfilesSection android={android} />
            <ProfileForm android={android} />
            <InstallSection android={android} />
        </main>
    );
}
