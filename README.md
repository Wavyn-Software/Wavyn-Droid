<div align="center">

<img src="public/icon.png" alt="Logo de Wavyn - Droid" width="112">

# Wavyn - Droid

Ejecuta aplicaciones de Android en Windows para usarlas como fuentes de vídeo en OBS Studio.

![version](https://img.shields.io/badge/version-0.2.0-blue?style=for-the-badge&logo=github)
[![Licencia: GPL-3.0](https://img.shields.io/badge/licencia-GPL--3.0-green?style=for-the-badge)](LICENSE)

</div>

> [!NOTE]
> En desarrollo: ya hay biblioteca de aplicaciones, catálogo, actualizaciones y perfiles de Android. Falta ejecutar las
> aplicaciones y llevarlas a OBS.

## Aplicaciones

-   **Biblioteca**: arrastra un APK, APKS, XAPK o APKM a la ventana. Los archivos se guardan tal como vienen, y una versión solo
    se cambia por otra igual o más nueva del mismo desarrollador.
-   **Catálogo**: las aplicaciones libres de [F-Droid](https://f-droid.org/), descargadas de su réplica oficial más rápida. Se
    comprueba la firma del índice y el SHA-256 de cada archivo.
-   **Actualizaciones**: cada 12 horas se buscan en el catálogo versiones nuevas de lo que hay en la biblioteca. Se puede quitar
    en los ajustes o en cada aplicación.

## Tus datos

Los ajustes se guardan en tu equipo, en `%APPDATA%\Wavyn-Droid`; Android, las aplicaciones y los datos de
los perfiles, en `%LOCALAPPDATA%\Wavyn-Droid`. Si ya tienes el SDK de Android Studio con su emulador, se usa ese. La aplicación usa el servidor de Wavyn
(`bcknd.xtomanuel.dev`), cuyo código no es público, para buscar actualizaciones.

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

### Cómo está hecha

| Carpeta                       | Contenido                                                                                  |
| ----------------------------- | ------------------------------------------------------------------------------------------ |
| `src/`                        | La interfaz: una SPA de React Router.                                                      |
| `desktop/`                    | La aplicación, en Rust: la ventana, la bandeja y las actualizaciones.                      |
| `desktop/src/server/`         | El servidor, dentro del mismo exe: la API (`/api`, puerto 5210) y la base de datos SQLite. |
| `desktop/src/server/android/` | El SDK de Android, los perfiles y el emulador.                                             |
| `installer/`                  | El instalador de NSIS.                                                                     |

Los componentes comunes con las demás aplicaciones están en [Wavyn-Core](https://github.com/Wavyn-Software/Wavyn-Core).

## Colaborar

Los errores y las ideas, en [issues](https://github.com/Wavyn-Software/Wavyn-Droid/issues). Para un cambio de código, abre
un pull request hacia `dev` después de pasar `pnpm typecheck` y `pnpm build`; si tocas `desktop/`, también `cargo fmt`,
`cargo clippy` y `cargo test`.

<details>
<summary>Publicar una versión (mantenedores)</summary>

Cada push a `dev` sube la versión con GitHub Actions según los mensajes de los commits, y crea la etiqueta y la release. Con
`[skip ci]` en el mensaje no lo hace.

| Mensaje del commit                           | Versión |
| -------------------------------------------- | ------- |
| `feat!`, `fix!`, `BREAKING CHANGE`, `major:` | MAJOR   |
| `feat:`, `feature:`, `add:`, `new:`          | MINOR   |
| Los demás (también `feat(ámbito):`)          | PATCH   |

`pnpm desktop:dist` integra `dev` en `main`, crea el instalador, lo sube y avisa a las aplicaciones abiertas. Usa las
variables de `.env.example`, que van en `.env`.

</details>

## Licencia

[GPL-3.0](LICENSE). El nombre y el logo de Wavyn no están incluidos.
