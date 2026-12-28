// In the pages of an app of APKMirror: a button that downloads the variant that suits the Android of the app (window.rs).
// It only follows the links of the page that the user would press, and only when the user presses it.
(() => {
    if (window.top !== window || !/(^|\.)apkmirror\.com$/.test(location.hostname)) return;

    /** In the language of the app (window.rs). */
    const TEXTS = __TEXTS__;
    /** The Android of the app: x86_64, version 17. */
    const ANDROID = 17;
    const FOLLOW = "wavyn-download";
    /** The user has pressed the button: for a while, the next pages go on until the download. */
    const FOLLOW_MS = 60_000;

    /** Icons of lucide (ISC), the ones of the rest of the app. */
    const DOWNLOAD = ["M12 15V3", "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", "m7 10 5 5 5-5"];
    const NONE = ["M4.929 4.929 19.07 19.071", "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0"];

    function icon(paths) {
        const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        const attributes = { width: 20, height: 20, viewBox: "0 0 24 24", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round" };

        for (const [name, value] of Object.entries(attributes)) svg.setAttribute(name, value);
        Object.assign(svg.style, { fill: "none", stroke: "currentColor", flexShrink: "0" });

        for (const path of paths) {
            const element = document.createElementNS(svg.namespaceURI, "path");

            element.setAttribute("d", path);
            svg.append(element);
        }

        return svg;
    }

    const isTest = text => /alpha|beta/i.test(text);

    /** The best variant of the table, or null if they are all for phones (ARM) or for a newer Android. */
    function bestVariant(rows) {
        const variants = rows.flatMap(row => {
            const link = row.querySelector("a[href*='-download/']");
            const cells = [...row.querySelectorAll(".table-cell")].map(cell => cell.textContent.trim().toLowerCase());

            if (!link || cells.length < 3) return [];

            const architecture = cells[1];
            const score = architecture.includes("x86_64") ? 2 : /universal|noarch/.test(architecture) ? 1 : 0;
            const android = Number.parseFloat(cells[2].replace(/^\D+/, "")) || 0;

            return score > 0 && android <= ANDROID ? [{ link, score }] : [];
        });

        return variants.sort((a, b) => b.score - a.score)[0]?.link ?? null;
    }

    /** What the button does in this page: the link to press, or why there is none. */
    function action() {
        const [section, , app, release, variant, download] = location.pathname.split("/").filter(Boolean);

        if (section !== "apk" || !app || download) return null;
        if (variant) return { link: document.querySelector("a.downloadButton[href*='/download/']") };

        if (release) {
            const rows = [...document.querySelectorAll(".variants-table .table-row")];

            return rows.length > 0 ? { link: bestVariant(rows), none: TEXTS.none } : null;
        }

        const releases = [...document.querySelectorAll("a.fontBlack[href*='-release/']")];

        return { link: releases.find(link => !isTest(link.textContent)) ?? releases[0] };
    }

    function press(link) {
        // The last step is the download itself
        if (link.matches(".downloadButton")) sessionStorage.removeItem(FOLLOW);
        else sessionStorage.setItem(FOLLOW, String(Date.now()));

        link.click();
    }

    function start() {
        const found = action();

        if (!found || (!found.link && !found.none)) return;

        const following = Date.now() - Number(sessionStorage.getItem(FOLLOW)) < FOLLOW_MS;

        sessionStorage.removeItem(FOLLOW);

        const button = document.createElement("button");

        button.type = "button";
        button.id = "__wavyn-download";
        button.disabled = !found.link;
        button.append(icon(found.link ? DOWNLOAD : NONE), found.link ? (following ? TEXTS.downloading : TEXTS.download) : found.none);
        Object.assign(button.style, {
            display: "flex", alignItems: "center", gap: "10px", position: "fixed", right: "24px", bottom: "24px", zIndex: "2147483646", padding: "14px 22px",
            border: "0", borderRadius: "10px", background: found.link ? "#3b82f6" : "#3f3f46", color: "#fff",
            font: "600 15px/1.2 'Segoe UI', sans-serif", textTransform: "none",
            cursor: found.link ? "pointer" : "default", boxShadow: "0 8px 30px rgba(0, 0, 0, 0.45)"
        });
        button.addEventListener("click", event => {
            if (event.isTrusted) press(found.link);
        });
        document.body.append(button);

        if (following && found.link) press(found.link);
    }

    if (document.readyState === "loading") addEventListener("DOMContentLoaded", start);
    else start();
})();
