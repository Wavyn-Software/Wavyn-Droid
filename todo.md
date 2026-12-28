# Pendiente

## Lo primero

-   [ ] Iniciar sesión en Nintendo dentro de la aplicación y comprobar que aparece **Zelda Notes**. No hay servicios de Google
    y no se sabe si los exige. Si no funciona, el resto pierde sentido.
-   [ ] Probar el panel y el overlay en OBS de verdad (solo se han probado en un navegador).

## Usar la tarjeta gráfica

Android dibuja con el procesador (SwiftShader) y por eso va lento. Con la gráfica funciona, pero falta llevar la imagen a Wavyn.
Medido al desplazarse por una lista a 900×1600 (i5-12400 y GTX 1650):

|                          | Tiempo por imagen | Imágenes lentas | CPU  |
| ------------------------ | ----------------- | --------------- | ---- |
| Ahora, con el procesador | 32 ms             | 23 %            | 39 % |
| Con la gráfica           | 14 ms             | 0 %             | 10 % |

Lo que se sabe:

-   Funciona con el QEMU 11.2.0 completo de MSYS2 (UCRT64) y
    `-device virtio-gpu-gl-pci,xres=1600,yres=1600,addr=0x1e -display sdl,gl=on`.
-   La ranura `addr=0x1e` es imprescindible: las reglas de SELinux de este LineageOS solo dejan leer los datos de la gráfica en
    las ranuras PCI 1, 2, 3 y 1e. En otra, Mesa dice «Failed to open any DRM device» y vuelve al procesador.
-   `sdl` abre una ventana y es incompatible con VNC, que es como Wavyn recibe la imagen. Con VNC hace falta
    `-display egl-headless`.
-   El emulador reducido que usa Wavyn (QEMU 11.0.2) se cierra con un fallo al activar la gráfica. El completo, no.

Lo que falta:

-   [ ] Compilar virglrenderer 1.3.0 (paquete de fuentes de MSYS2) con un arreglo. Con `egl-headless`, QEMU rechaza todas las
    imágenes (`ctrl 0x103, error 0x1203`) porque `vrend_renderer_resource_d3d11_texture2d` devuelve `EINVAL` si la imagen no se
    puede compartir con Direct3D: tiene que devolver `0`. En `vrend_resource_d3d_init`, el camino de error libera
    `gr->d3d_tex2d` en lugar de `d3d_tex2d`. El arreglo está sin probar.
-   [ ] Medir con `egl-headless` y VNC: copiar cada imagen de la gráfica también cuesta.
-   [ ] Rehacer el emulador reducido desde el completo, con `libEGL.dll` y `libGLESv2.dll`.
-   [ ] Volver a SwiftShader si el PC no puede usar la gráfica.
-   [ ] Con la gráfica, revisar la resolución (1080×1920) y el número de procesadores (`machine.rs`).

## Que funcione en cualquier PC

-   [ ] Descargar Android la primera vez o incluirlo en el instalador (3,6 GB en `%LOCALAPPDATA%\Wavyn-Droid\Android`).
-   [ ] Quitar del disco base la clave de adb del PC donde se preparó, **antes de repartirlo**.
-   [ ] La autorización de adb del primer inicio (`accept()` en `android/adb.rs`): pulsa en puntos fijos de una pantalla de
    1280, y ahora es de 1600. No se ha probado en otro PC.
-   [ ] Revisar las licencias y marcas de LineageOS, QEMU y lo que los acompaña, y publicar las fuentes que exijan.
-   [ ] Avisar con claridad si falta la virtualización, y cómo activarla.
-   [ ] Probar en un PC con más memoria y con gráficas de AMD e Intel.

## Mejoras

-   [ ] Menos memoria: ahora son unos 1,65 GB. Con 1152 MB asignados va a tirones.
-   [ ] Inicio más rápido: ahora son unos 40 s. No se puede guardar el estado de Android porque QEMU no lo permite con el
    hipervisor de Windows.
-   [ ] Ocultar en el overlay la barra de estado y el círculo del ratón.
-   [ ] Probar aplicaciones con datos aparte (OBB).
-   [ ] Pantalla de diagnóstico para enviar los registros.
-   [ ] Rutas de Droid en el servidor de Wavyn: la búsqueda de actualizaciones da 404.
-   [ ] Icono definitivo de la aplicación.
