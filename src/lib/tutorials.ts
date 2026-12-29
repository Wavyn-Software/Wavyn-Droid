// src/lib/tutorials.ts

import type { TutorialDefinition } from "@wavyn/core/components/Tutorial/steps";

/** El tutorial de cada página: qué señala cada paso y, si no está en la página, qué captura enseña. */
export const TUTORIALS = {
    home: {
        id: "droid.home",
        steps: [
            {
                title: "droid.tutorial.home.welcome",
                text: "droid.tutorial.home.welcomeText"
            },
            {
                title: "droid.tutorial.home.catalog",
                text: "droid.tutorial.home.catalogText",
                target: '[data-tutorial="catalog"]'
            },
            {
                title: "droid.tutorial.home.file",
                text: "droid.tutorial.home.fileText",
                target: '[data-tutorial="add"]'
            },
            {
                title: "droid.tutorial.home.app",
                text: "droid.tutorial.home.appText",
                target: ".app-item",
                image: "home-app"
            },
            {
                title: "droid.tutorial.home.tools",
                text: "droid.tutorial.home.toolsText",
                target: ".library-tools"
            },
            {
                title: "droid.tutorial.home.settings",
                text: "droid.tutorial.home.settingsText",
                target: '[data-tutorial="settings"]'
            }
        ]
    },
    catalog: {
        id: "droid.catalog",
        steps: [
            {
                title: "droid.tutorial.catalog.search",
                text: "droid.tutorial.catalog.searchText",
                target: ".library-tools"
            },
            {
                title: "droid.tutorial.catalog.results",
                text: "droid.tutorial.catalog.resultsText",
                image: "catalog-results"
            },
            {
                title: "droid.tutorial.catalog.download",
                text: "droid.tutorial.catalog.downloadText",
                image: "catalog-download"
            },
            {
                title: "droid.tutorial.catalog.library",
                text: "droid.tutorial.catalog.libraryText",
                image: "home-app"
            }
        ]
    },
    run: {
        id: "droid.run",
        steps: [
            {
                title: "droid.tutorial.run.start",
                text: "droid.tutorial.run.startText"
            },
            {
                title: "droid.tutorial.run.controls",
                text: "droid.tutorial.run.controlsText",
                target: '[data-tutorial="controls"]'
            },
            {
                title: "droid.tutorial.run.overlay",
                text: "droid.tutorial.run.overlayText",
                target: '[data-tutorial="overlay"]'
            },
            {
                title: "droid.tutorial.run.panel",
                text: "droid.tutorial.run.panelText",
                target: '[data-tutorial="panel"]'
            },
            {
                title: "droid.tutorial.run.stop",
                text: "droid.tutorial.run.stopText",
                target: '[data-tutorial="stop"]'
            }
        ]
    }
} satisfies Record<string, TutorialDefinition>;
