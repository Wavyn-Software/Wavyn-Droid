# Pendiente

## Lo primero

-   [ ] Comprobar que aparece **Zelda Notes** con una cuenta de Nintendo vinculada a una consola. Iniciar sesión ya funciona, sin
    servicios de Google.
-   [ ] Probar el panel y el overlay en OBS de verdad (solo se han probado en un navegador).

## Actualizaciones, en todos los proyectos de Wavyn (Core, APP, Moderation y Droid)

-   [ ] Que todas las aplicaciones de escritorio se actualicen así:
    -   La página solo enseña el progreso de la descarga. Debajo del botón de actualizar no sale el de la instalación.
    -   El botón de actualizar abre la ventana de la actualización (`desktop/setup.rs` de Core) y, en cuanto está en pantalla, se
        cierra la aplicación.
    -   Los cambios empiezan cuando el proceso de la aplicación ha terminado. Si la actualización falla, se vuelve a abrir la
        versión que había.

    Droid ya lo hace así, salvo un detalle: la ventana espera a que quede libre el puerto (`wait_for_port`, en Core) y es el
    instalador el que espera a que termine el proceso. Falta en Core que `updater::start` pase el PID (`--pid`) y que
    `Job::run` espere a ese proceso antes de ejecutar el instalador. Al cambiarlo hay que adaptar cada aplicación (su
    `main.rs` lee los argumentos de `--update`) y subirles la versión de Core. Está hecho y probado en Pedidos y en la
    Presentación de El Cohete BOOM (`desktop/src/setup.rs` y `winsys::wait_for_exit`).

-   [ ] Que el desinstalador tenga la misma ventana que el instalador, también en Droid: pregunta antes (con «Cancelar»), enseña
    los pasos y el registro, y al terminar dice que los datos se conservan.
    -   En el `.nsi`: un `un.onInit` que, si no es silencioso, copia la aplicación a `$PLUGINSDIR\uninstall.exe` y la abre con
        `--uninstall "$EXEPATH" "$INSTDIR"`. Si termina con 0, sale; si no (no hay WebView2), siguen las páginas de NSIS. También
        tiene que leer `--log`, como el instalador.
    -   En `setup.rs` y `setup.html` de Core: la ventana ejecuta ese mismo desinstalador con `/S --log _?=<carpeta>`. Con `_?` no
        hace otra copia y se puede esperar a que termine. Hay que añadir los textos en todos los idiomas.
    -   En el `main.rs` de cada aplicación: atender `--uninstall` antes que nada, como `--setup`.

    Está hecho y probado en Pedidos y en la Presentación de El Cohete BOOM.

## Que funcione en cualquier PC

-   [ ] Probar con gráficas de AMD e Intel. Solo se ha probado con NVIDIA. Si el emulador se cierra con la gráfica, Wavyn pasa
    solo al procesador y lo recuerda; si se queda colgado, la siguiente vez lo vuelve a intentar.

## Mejoras

-   [ ] Probar una aplicación real con datos aparte (OBB). La copia ya funciona, pero solo se ha probado con archivos de
    prueba.

## Lo que se ha medido

Al desplazarse por una lista, con 1280 MB (i9-11900KF y RTX 3070 Ti). «Lentas» son las imágenes que Android no dibuja a tiempo:

|                                      | Tiempo por imagen | Lentas | CPU  | Imágenes por segundo en OBS |
| ------------------------------------ | ----------------- | ------ | ---- | --------------------------- |
| Procesador, 900×1600 (1536 MB)       | 20 ms             | 8 %    | 35 % | 22                          |
| Gráfica con Direct3D, 900×1600       | 38 ms             | 37 %   | 35 % | 23                          |
| Gráfica con OpenGL, 1080×1920 (este) | 13 ms             | 1 %    | 17 % | 39                          |

-   ANGLE usa Direct3D si no se le dice otra cosa, y ahí el arranque tiene parones de 9 segundos. Con Vulkan, QEMU se cierra.
-   La ranura PCI `addr=0x1e` es imprescindible: SELinux solo deja leer los datos de la gráfica en las ranuras 1, 2, 3 y 1e.
-   Con 1280 MB, Android cerraba la aplicación de Nintendo mientras se iniciaba sesión en el navegador (error 2817-0115). Con
    2048 MB cierra 5 procesos en vez de 15, y QEMU ocupa unos 2,3 GB en vez de 1,5.
-   Sin `android_zram=1` (memoria comprimida), con 1280 MB va a tirones.
-   No se puede guardar el estado de Android para que arranque antes: QEMU no lo permite con el hipervisor de Windows.
