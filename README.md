<div align="center">

<a href="README.md"><img src="docs/readme/flags/en-active.svg" height="28" alt="English"></a> <a href="docs/readme/README.es.md"><img src="docs/readme/flags/es.svg" height="28" alt="Español"></a>

<img src="public/icon.png" alt="Wavyn - Droid logo" width="112">

# Wavyn - Droid

Run Android apps on Windows and use them as video sources in OBS Studio.

[![version](https://img.shields.io/badge/version-0.6.3-blue?style=for-the-badge&logo=github)](https://bcknd.xtomanuel.dev/wavyn-droid/download)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-green?style=for-the-badge)](LICENSE)

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-3978f6?style=for-the-badge&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nI2ZmZic%2BPHBhdGggZD0nTTAgMGgxMXYxMUgwek0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6TTEzIDEzaDExdjExSDEzeicvPjwvc3ZnPg%3D%3D&logoColor=white)](https://bcknd.xtomanuel.dev/wavyn-droid/download)
[![Changes in each version](https://img.shields.io/badge/Changes_in_each_version-30363d?style=for-the-badge&logo=keepachangelog&logoColor=white)](https://github.com/Wavyn-Software/Wavyn-Droid/releases)
[![Report a problem](https://img.shields.io/badge/Report_a_problem-c93c37?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Wavyn-Software/Wavyn-Droid/issues)

</div>

## Apps

-   **Library**: drag an APK, APKS, XAPK or APKM onto the window. The files are kept as they come, and a version is only replaced
    by the same or a newer one from the same developer.
-   **Catalog**: [APKMirror](https://www.apkmirror.com/) opens inside the window. The “Download for Wavyn” button picks the
    variant that works on a PC and adds it to the library. Wavyn is not affiliated with this store.
-   **Ads**: the ones in the store are blocked with [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home) (GPL-3.0),
    which is downloaded from its page the first time.
-   **Updates**: every 12 hours Wavyn checks the APKMirror RSS feed of the apps you downloaded there and tells you if there is a
    new version. You download it from its page and it is replaced automatically. The others have a button to look for updates.

### Running them and taking them to OBS

Click an app to open it inside the window. The first time, Wavyn downloads the Android it needs (1.3 GB) and sets it up by
itself in a few minutes; you need 8 GB of free space. After that, this hidden Android starts in about half a minute and uses
around 2.3 GB of RAM until you go back to the home page, click **Turn off** or close Wavyn; the data of the apps is kept. A bar
tells you how long is left, based on how long it took before on your PC.

If a version of Wavyn brings a newer Android, it is installed when you open an app, without losing your apps or their data. If
something fails, the one you had comes back.

The emulator gives way to other programs, on both the processor and the graphics card, so it doesn't get in the way during a
stream.

Apps are drawn with the graphics card, at 1080×1920. If yours isn't compatible, Wavyn uses the processor, at 900×1600.

The **Esc** key works as Android's “Back” button. On the same screen you can choose phone or tablet, rotate it and copy the links for OBS:

-   **Overlay**: only the image, without a background. For a browser source.
-   **Panel**: with the controls. For a custom browser dock.

Both links are always the same and show whichever app is running.

The language is the one of Wavyn, and the time zone, the one of Windows. This Android is [LineageOS](https://lineageos.org/),
without Google services: apps that depend on them may fail. It needs virtualization turned on in the BIOS and the “Windows
Hypervisor Platform” feature of Windows; if something is missing, the app tells you what to turn on.

If something fails, you can create a report in the settings with the details of the PC and the latest logs. It isn't sent
automatically.

## Your data

The settings are stored on your PC, in `%APPDATA%\Wavyn-Droid`; the apps, in `%LOCALAPPDATA%\Wavyn-Droid`. The app uses the
Wavyn server, whose code is not public, to look for updates.

If the app fails, it sends the error to [Sentry](https://sentry.io/), with its version and the Windows version, so it can be
fixed.
You can turn this off when installing it or in the settings.

## Code signing policy

The installers are not signed yet, so Windows may show a warning when you open them. We are preparing it: free code signing
provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Only what [GitHub Actions](.github/workflows/installer.yml) builds from the code of this repository is signed.
- Committers and reviewers: [members of Wavyn Software](https://github.com/orgs/Wavyn-Software/people).
- Approvers: [owners of Wavyn Software](https://github.com/orgs/Wavyn-Software/people?query=role%3Aowner). They approve each
  version by hand.
- Privacy: what the app stores and sends is in [Your data](#your-data).

## Development

You need Windows, [Node.js](https://nodejs.org/), [pnpm](https://pnpm.io/), [Rust](https://rustup.rs/) and the Visual Studio
Build Tools.

```bash
git clone https://github.com/Wavyn-Software/Wavyn-Droid.git
cd Wavyn-Droid
pnpm install
pnpm desktop:dev
```

`pnpm desktop:dev` opens the app at `http://localhost:5210` without installing it. The interface reloads when you change it,
and the Rust part is rebuilt automatically.

| Command                      | What it does                                                                    |
| ---------------------------- | ------------------------------------------------------------------------------- |
| `pnpm typecheck`             | Checks the types of the interface.                                              |
| `pnpm build`                 | Builds the interface in `build/client`.                                         |
| `cargo test` (in `desktop/`) | Runs the tests of the desktop app.                                              |
| `pnpm desktop:package`       | Creates the installer in `release/`. It needs NSIS: `winget install NSIS.NSIS`. |

Set the `WAVYN_BACKEND_URL` variable to use another server instead of the public one.

Android and its emulator are stored in `%LOCALAPPDATA%\Wavyn-Droid\Android`. Deleting `device` leaves it as new; deleting the
whole folder makes it download again.

### How it is built

| Folder                        | Contents                                                                                  |
| ----------------------------- | ----------------------------------------------------------------------------------------- |
| `src/`                        | The interface: a React Router SPA.                                                        |
| `desktop/`                    | The app, in Rust: the window, the tray icon and the updates.                              |
| `desktop/src/server/`         | The server, inside the same exe: the API (`/api`, port 5210) and the SQLite database.     |
| `desktop/src/server/library/` | The library: importing apps, the store and their versions.                                |
| `desktop/src/server/android/` | The hidden Android: the virtual machine (QEMU), its commands (adb) and its screen (VNC).  |
| `emulator/`                   | The recipe of the emulator: a reduced QEMU, with its patches.                             |
| `installer/`                  | The NSIS installer.                                                                       |

The components shared with the other apps are in [Wavyn - Core](https://github.com/Wavyn-Software/Wavyn-Core).

## Contributing

Bugs and ideas go in the [issues](https://github.com/Wavyn-Software/Wavyn-Droid/issues), in English or Spanish. To change the
code, open a pull request to `dev` once `pnpm typecheck` and `pnpm build` pass; if you touch `desktop/`, also `cargo fmt`,
`cargo clippy` and `cargo test`.

<details>
<summary>Publishing a version (maintainers)</summary>

Each push to `dev` raises the version with GitHub Actions, based on the commit messages, and creates the tag and the release.
With `[skip ci]` in the message it doesn't.

| Commit message                                                         | Version |
| ---------------------------------------------------------------------- | ------- |
| `feat!`, `fix!`, `BREAKING CHANGE`, `major:`                           | MAJOR   |
| `feat:`, `feature:`, `add:`, `new:` (also with a scope: `feat(chat):`) | MINOR   |
| Any other                                                              | PATCH   |

The changelog comes out in every language: Spanish from the subject of the commit, and English from a line at the end of the
message:

```text
feat(chat): emotes de 7TV en el Multi Chat

Changelog-en: feat(chat): 7TV emotes in the Multi Chat
```

To change the emulator, edit `emulator/` and push a tag `emulator-<QEMU version>-<number>`: GitHub Actions builds it and
publishes it with its sources. The app uses the one pinned, with its SHA-256, in `desktop/src/server/android/download.rs`.

To change the version of Android, point that file to the new ZIP and recovery (`ANDROID` and `RECOVERY`), and check in
`prepare.rs` where the partitions and `product` are, as its size changes between versions. Try it on an Android that already has
apps before publishing it: that is what everybody will have.

`pnpm desktop:dist` merges `dev` into `main`, creates the installer, uploads it and notifies the open apps. It uses the
variables of `.env.example`, which go in `.env`.

</details>

## Use of AI

The initial code of Wavyn was written by hand. Since then, it has been refactored, improved and optimized using AI.

## License

[GPL-3.0](LICENSE). The Wavyn name and logo are not included.

What Wavyn downloads the first time has its own licenses and comes from these pages:

-   **Android**: [LineageOS](https://lineageos.org/), in the
    [build for virtual machines by jqssun](https://github.com/jqssun/android-lineage-qemu). Wavyn doesn't distribute it and isn't
    affiliated with LineageOS, which is a trademark of its owners.
-   **adb**: [Google's Android tools](https://developer.android.com/tools/releases/platform-tools).
-   **Emulator**: [QEMU](https://www.qemu.org/) (GPL-2.0) and its libraries. Their licenses are included, and their sources are next
    to it in the [releases](https://github.com/Wavyn-Software/Wavyn-Droid/releases) of this repository.
