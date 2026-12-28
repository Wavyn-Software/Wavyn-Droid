<div align="center">

<img src="public/icon.png" alt="Logo de Wavyn - Droid" width="112">

# Wavyn - Droid

Aplicación de escritorio de Wavyn para Windows.

![version](https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge&logo=github)
[![Licencia: GPL-3.0](https://img.shields.io/badge/licencia-GPL--3.0-green?style=for-the-badge)](LICENSE)

</div>

> [!NOTE]
> En desarrollo: de momento solo está la base de la aplicación (ventana, bandeja, ajustes, instalador y actualizaciones).

## Tus datos

Los ajustes se guardan en tu equipo, en `%APPDATA%\Wavyn-Droid`. La aplicación usa el servidor de Wavyn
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

| Comando | Qué hace |
| --- | --- |
| `pnpm typecheck` | Comprueba los tipos de la interfaz. |
| `pnpm build` | Compila la interfaz en `build/client`. |
| `cargo test` (en `desktop/`) | Ejecuta los tests de la aplicación de escritorio. |
| `pnpm desktop:package` | Crea el instalador en `release/`. Necesita NSIS: `winget install NSIS.NSIS`. |

Con la variable `WAVYN_BACKEND_URL` se usa otro servidor en vez del publicado.

### Cómo está hecha

| Carpeta | Contenido |
| --- | --- |
| `src/` | La interfaz: una SPA de React Router. |
| `desktop/` | La aplicación, en Rust: la ventana, la bandeja y las actualizaciones. |
| `desktop/src/server/` | El servidor, dentro del mismo exe: la API (`/api`, puerto 5210) y la base de datos SQLite. |
| `installer/` | El instalador de NSIS. |

Los componentes comunes con las demás aplicaciones están en [Wavyn-Core](https://github.com/Wavyn-Software/Wavyn-Core).

## Colaborar

Los errores y las ideas, en [issues](https://github.com/Wavyn-Software/Wavyn-Droid/issues). Para un cambio de código, abre
un pull request hacia `dev` después de pasar `pnpm typecheck` y `pnpm build`; si tocas `desktop/`, también `cargo fmt`,
`cargo clippy` y `cargo test`.

<details>
<summary>Publicar una versión (mantenedores)</summary>

Cada push a `dev` sube la versión con GitHub Actions según los mensajes de los commits, y crea la etiqueta y la release. Con
`[skip ci]` en el mensaje no lo hace.

| Mensaje del commit | Versión |
| --- | --- |
| `feat!`, `fix!`, `BREAKING CHANGE`, `major:` | MAJOR |
| `feat:`, `feature:`, `add:`, `new:` | MINOR |
| Los demás (también `feat(ámbito):`) | PATCH |

`pnpm desktop:dist` integra `dev` en `main`, crea el instalador, lo sube y avisa a las aplicaciones abiertas. Usa las
variables de `.env.example`, que van en `.env`.

</details>

## Licencia

[GPL-3.0](LICENSE). El nombre y el logo de Wavyn no están incluidos.
