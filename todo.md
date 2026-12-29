# Pendiente

## Lo primero

-   [ ] Iniciar sesión en Nintendo dentro de la aplicación y comprobar que aparece **Zelda Notes**. No hay servicios de Google
    y no se sabe si los exige. Si no funciona, el resto pierde sentido.
-   [ ] Probar el panel y el overlay en OBS de verdad (solo se han probado en un navegador).

## Que funcione en cualquier PC

-   [ ] Probar con gráficas de AMD e Intel. Solo se ha probado con NVIDIA. Si el emulador se cierra con la gráfica, Wavyn pasa
    solo al procesador y lo recuerda; si se queda colgado, la siguiente vez lo vuelve a intentar.
-   [ ] Desplegar server-backend: las rutas de Droid (versión, instalador y changelog) ya están hechas; hasta entonces, la
    búsqueda de actualizaciones falla.

## Mejoras

-   [ ] Icono definitivo de la aplicación.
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
-   Sin `android_zram=1` (memoria comprimida), con 1280 MB va a tirones.
-   No se puede guardar el estado de Android para que arranque antes: QEMU no lo permite con el hipervisor de Windows.
