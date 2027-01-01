<div align="center">

<a href="../../README.md"><img src="flags/en.svg" height="28" alt="English"></a> <a href="README.es.md"><img src="flags/es-active.svg" height="28" alt="Español"></a>

<img src="../../public/icon.png" alt="Logo de Wavyn - Droid" width="112">

# Wavyn - Droid

Ejecuta aplicaciones de Android en Windows para usarlas como fuentes de vídeo en OBS Studio.

[![version](https://img.shields.io/badge/version-0.6.3-blue?style=for-the-badge&logo=github)](https://bcknd.xtomanuel.dev/wavyn-droid/download)
[![Licencia: GPL-3.0](https://img.shields.io/badge/licencia-GPL--3.0-green?style=for-the-badge)](../../LICENSE)

[![Descargar para Windows](https://img.shields.io/badge/Descargar_para_Windows-3978f6?style=for-the-badge&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nI2ZmZic%2BPHBhdGggZD0nTTAgMGgxMXYxMUgwek0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6TTEzIDEzaDExdjExSDEzeicvPjwvc3ZnPg%3D%3D&logoColor=white)](https://bcknd.xtomanuel.dev/wavyn-droid/download)
[![Cambios de cada versión](https://img.shields.io/badge/Cambios_de_cada_versi%C3%B3n-30363d?style=for-the-badge&logo=keepachangelog&logoColor=white)](https://github.com/Wavyn-Software/Wavyn-Droid/releases)
[![Avisar de un problema](https://img.shields.io/badge/Avisar_de_un_problema-c93c37?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Wavyn-Software/Wavyn-Droid/issues)

</div>

## Aplicaciones

-   **Biblioteca**: arrastra un APK, APKS, XAPK o APKM a la ventana. Los archivos se guardan tal como vienen, y una versión solo
    se cambia por otra igual o más nueva del mismo desarrollador.
-   **Catálogo**: [APKMirror](https://www.apkmirror.com/) se abre dentro de la ventana. El botón «Descargar para Wavyn» elige
    la variante que funciona en un PC y la añade a la biblioteca. Wavyn no tiene relación con esta tienda.
-   **Publicidad**: la de la tienda se bloquea con [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home) (GPL-3.0),
    que se descarga de su página la primera vez.
-   **Actualizaciones**: Wavyn mira cada 12 horas el canal RSS de APKMirror de las aplicaciones que descargaste
    allí y te avisa si hay versión nueva. La descargas en su página y se cambia sola. Las demás tienen un botón para buscarlas.

### Ejecutarlas y llevarlas a OBS

Pulsa una aplicación para abrirla dentro de la ventana. La primera vez, Wavyn descarga el Android que necesita (1,3 GB) y lo
prepara solo en unos minutos; hacen falta 8 GB libres. Después, ese Android oculto se inicia en medio minuto y usa unos
2,3 GB de RAM hasta que vuelves al inicio, pulsas **Apagar** o cierras Wavyn; los datos de las aplicaciones se conservan. Una
barra dice cuánto falta, según lo que ha tardado otras veces en tu PC.

Si una versión de Wavyn trae un Android más nuevo, se pone al abrir una aplicación, sin perder las que tienes ni sus datos. Si
algo falla, vuelve el que tenías.

El emulador cede el paso a los demás programas, en el procesador y en la gráfica, para no molestar en mitad de un directo.

Las aplicaciones se dibujan con la tarjeta gráfica, a 1080×1920. Si la tuya no es compatible, Wavyn usa el procesador, a
900×1600.

La tecla **Esc** hace de botón «Atrás» de Android. En la misma pantalla puedes elegir móvil o tableta, girarla y copiar los enlaces para OBS:

-   **Overlay**: solo la imagen, sin fondo. Es para una fuente de navegador.
-   **Panel**: con los controles. Es para un panel de navegador personalizado.

Los dos enlaces son siempre los mismos y muestran la aplicación que se esté ejecutando.

El idioma es el de Wavyn, y la zona horaria, la de Windows. Ese Android es [LineageOS](https://lineageos.org/), sin servicios
de Google: las aplicaciones que dependen de ellos pueden fallar. Necesita la virtualización activada en la BIOS y la
característica de Windows «Plataforma del hipervisor de Windows»; si falta algo, la aplicación dice qué activar.

Si algo falla, en los ajustes puedes crear un informe con los datos del PC y los últimos registros. No se envía solo.

## Tus datos

Los ajustes se guardan en tu equipo, en `%APPDATA%\Wavyn-Droid`; las aplicaciones, en
`%LOCALAPPDATA%\Wavyn-Droid`. La aplicación usa el servidor de Wavyn, cuyo código no es público, para
buscar actualizaciones.

Si la aplicación falla, envía el error a [Sentry](https://sentry.io/), con su versión y la de Windows, para poder corregirlo.
Se puede desactivar al instalarla o en los ajustes.

## Política de firma de código

Los instaladores todavía no van firmados, así que Windows puede mostrar un aviso al abrirlos. Lo estamos preparando: firma de
código gratuita de [SignPath.io](https://about.signpath.io), con certificado de [SignPath Foundation](https://signpath.org).

- Solo se firma lo que [GitHub Actions](../../.github/workflows/installer.yml) compila con el código de este repositorio.
- Autores y revisores: [los miembros de Wavyn Software](https://github.com/orgs/Wavyn-Software/people).
- Quién aprueba las firmas: [los propietarios de Wavyn Software](https://github.com/orgs/Wavyn-Software/people?query=role%3Aowner).
  Aprueban cada versión a mano.
- Privacidad: lo que la aplicación guarda y envía está en [Tus datos](#tus-datos).

## Desarrollo

Necesitas Windows, [Node.js](https://nodejs.org/), [pnpm](https://pnpm.io/), [Rust](https://rustup.rs/) y las Visual Studio
Build Tools.

```bash
git clone https://github.com/Wavyn-Software/Wavyn-Droid.git
cd Wavyn-Droid
pnpm install
pnpm desktop:dev
```

`pnpm desktop:dev` abre la aplicación en `http://localhost:5210` sin instalarla. La interfaz se recarga al cambiarla y la
parte de Rust se vuelve a compilar sola.

| Comando                      | Qué hace                                                                     |
| ---------------------------- | ---------------------------------------------------------------------------- |
| `pnpm typecheck`             | Comprueba los tipos de la interfaz.                                          |
| `pnpm build`                 | Compila la interfaz en `build/client`.                                       |
| `cargo test` (en `desktop/`) | Ejecuta los tests de la aplicación de escritorio.                            |
| `pnpm desktop:package`       | Crea el instalador en `release/`. Necesita NSIS: `winget install NSIS.NSIS`. |

Con la variable `WAVYN_BACKEND_URL` se usa otro servidor en vez del publicado.

El Android y su emulador se guardan en `%LOCALAPPDATA%\Wavyn-Droid\Android`. Borrar `device` lo deja como nuevo; borrar la
carpeta entera hace que se descargue otra vez.

### Cómo está hecha

| Carpeta                       | Contenido                                                                                  |
| ----------------------------- | ------------------------------------------------------------------------------------------ |
| `src/`                        | La interfaz: una SPA de React Router.                                                      |
| `desktop/`                    | La aplicación, en Rust: la ventana, la bandeja y las actualizaciones.                      |
| `desktop/src/server/`         | El servidor, dentro del mismo exe: la API (`/api`, puerto 5210) y la base de datos SQLite. |
| `desktop/src/server/library/` | La biblioteca: importar aplicaciones, la tienda y sus versiones.                           |
| `desktop/src/server/android/` | El Android oculto: la máquina virtual (QEMU), sus órdenes (adb) y su pantalla (VNC).       |
| `emulator/`                   | La receta del emulador: un QEMU reducido, con sus arreglos.                                |
| `installer/`                  | El instalador de NSIS.                                                                     |

Los componentes comunes con las demás aplicaciones están en [Wavyn - Core](https://github.com/Wavyn-Software/Wavyn-Core).

## Colaborar

Los errores y las ideas, en [issues](https://github.com/Wavyn-Software/Wavyn-Droid/issues). Para un cambio de código, abre
un pull request hacia `dev` después de pasar `pnpm typecheck` y `pnpm build`; si tocas `desktop/`, también `cargo fmt`,
`cargo clippy` y `cargo test`.

<details>
<summary>Publicar una versión (mantenedores)</summary>

Cada push a `dev` sube la versión con GitHub Actions según los mensajes de los commits, y crea la etiqueta y la release. Con
`[skip ci]` en el mensaje no lo hace.

| Mensaje del commit                                                      | Versión |
| ----------------------------------------------------------------------- | ------- |
| `feat!`, `fix!`, `BREAKING CHANGE`, `major:`                            | MAJOR   |
| `feat:`, `feature:`, `add:`, `new:` (también con ámbito: `feat(chat):`) | MINOR   |
| Los demás                                                               | PATCH   |

El changelog sale en todos los idiomas: en español, el asunto del commit; en inglés, una línea al final del mensaje:

```text
feat(chat): emotes de 7TV en el Multi Chat

Changelog-en: feat(chat): 7TV emotes in the Multi Chat
```

Para cambiar el emulador, edita `emulator/` y sube una etiqueta `emulator-<versión de QEMU>-<número>`: GitHub Actions lo
compila y lo publica con sus fuentes. La aplicación usa el que está apuntado, con su SHA-256, en
`desktop/src/server/android/download.rs`.

Para cambiar la versión de Android, apunta ahí el ZIP y la recuperación nuevos (`ANDROID` y `RECOVERY`) y revisa en
`prepare.rs` dónde están las particiones y `product`, que cambia de tamaño entre versiones. Pruébalo sobre un Android con
aplicaciones antes de publicarlo: es lo que tendrá todo el mundo.

`pnpm desktop:dist` integra `dev` en `main`, crea el instalador, lo sube y avisa a las aplicaciones abiertas. Usa las
variables de `.env.example`, que van en `.env`.

</details>

## Uso de IA

El código inicial de Wavyn se escribió a mano. Después se ha refactorizado, mejorado y optimizado usando IA.

## Licencia

[GPL-3.0](../../LICENSE). El nombre y el logo de Wavyn no están incluidos.

Lo que Wavyn descarga la primera vez tiene sus propias licencias y viene de estas páginas:

-   **Android**: [LineageOS](https://lineageos.org/), en la
    [compilación para máquinas virtuales de jqssun](https://github.com/jqssun/android-lineage-qemu). Wavyn no la reparte ni tiene
    relación con LineageOS, que es una marca de sus dueños.
-   **adb**: las [herramientas de Android de Google](https://developer.android.com/tools/releases/platform-tools).
-   **Emulador**: [QEMU](https://www.qemu.org/) (GPL-2.0) y sus bibliotecas. Sus licencias van dentro, y sus fuentes, junto a él en
    las [releases](https://github.com/Wavyn-Software/Wavyn-Droid/releases) de este repositorio.
