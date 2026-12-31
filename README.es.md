# VoiceGG

*La IA de SteelSeries Sonar para tu micrófono, sin GG abierto ni periféricos SteelSeries.* · [English](README.md)

VoiceGG nació para eso: usar la cancelación de ruido con IA de **SteelSeries Sonar** (SteelSeries **GG**, de ahí el
nombre) en una app pequeña y nativa para Windows, que entrega tu voz limpia a Discord, OBS o cualquier otro programa
como un micrófono virtual. Importas el modelo de tu propio SteelSeries GG con un botón y todo ocurre en tu PC.

VoiceGG no incluye el modelo de Sonar. Mientras no lo importes funciona con una IA libre, FastEnhancer.

> **0.1.0-alpha.** Versión temprana de prueba: funciona en el PC de su autor y casi no se ha probado en otros.
>
> ## [⬇️ Descargar VoiceGG para Windows](https://github.com/Calcrack/VoiceGG/releases/latest/download/VoiceGG-Portable-x64.zip)
> Descomprime el .zip y abre `VoiceGG.exe`.

| | |
|---|---|
| ![Ventana principal](docs/images/active-dark-es.png) | ![Ajustes](docs/images/settings-dark-es.png) |

*Imágenes generadas por las pruebas de la interfaz, con datos de ejemplo.*

## Requisitos
- Windows 11 de 64 bits. Windows 10 (1809 o posterior) debería funcionar, pero está sin probar.
- Cualquier micrófono que Windows reconozca.
- [VB-CABLE](https://www.vb-cable.com), el micrófono virtual. La app lo descarga de VB-Audio cuando lo pides; necesita
  permiso de administrador una vez.
- **SteelSeries GG** instalado, o tu archivo `Sonar.APO.dll`, para usar Sonar: mira más abajo.
- Sin Sonar: trae [FastEnhancer](https://github.com/aask1357/fastenhancer) y dos modelos basados en él, *Medium v9* y
  *Tono 9*. **Sus autores avisan de que se entrenó en parte con datos no comerciales**: si ganas dinero con tus
  directos, usarlo es bajo tu responsabilidad. [Comparación](docs/MODEL_COMPARISON.md).
- Unos 30 MB de memoria para el motor y 110 MB con la ventana abierta.

## Usar Sonar
En **Ajustes > Audio**, pulsa **Importar de SteelSeries**, o **Elegir archivo** y selecciona tu `Sonar.APO.dll` (suele
estar en `C:\Program Files\SteelSeries\GG\apps\sonar\driver\apoDriverPackage`). El archivo no sale de tu PC: VoiceGG
guarda una copia en `%LOCALAPPDATA%\VoiceGG`, lee el modelo como datos y nunca lo ejecuta. Es de SteelSeries, y te toca
a ti comprobar si sus condiciones permiten este uso.

## Uso
1. Abre `VoiceGG.exe` y sigue lo que te pida.
2. Importa Sonar (arriba) y elígelo como modelo en la pantalla principal.
   Pulsa **Encender**.
3. En Discord elige **VoiceGG - Microphone** como dispositivo de entrada y apaga su propia supresión de ruido.

Si ya tenías VB-CABLE, seguirá llamándose *CABLE Output* hasta que pulses **Renombrar** en Ajustes. Es VB-CABLE,
de VB-Audio, con otro nombre en Windows: su controlador no se modifica. Discord puede necesitar un reinicio para mostrar el nombre nuevo.

**Silenciar** deja VoiceGG encendido; **Apagar** suelta el micrófono; **Sin IA** envía tu voz sin limpiar ni efectos.

En **Efectos de voz** hay tres perfiles (Natural, Gaming, Stream) y compresor, filtro de graves, de-esser, cuerpo,
presencia y volumen. Todos empiezan apagados.

**Ctrl+Alt+M** te silencia desde cualquier programa. Se cambia en Ajustes.

Al cerrar la ventana, el motor sigue junto al reloj. *Salir por completo* lo detiene y los demás dejan de oírte.

## Limitaciones conocidas
- *Escucharme* suena por Windows. Si compartes pantalla con sonido, los demás lo oirán.
- Si otro programa ocupa el cable, tu voz puede oírse doble al compartir sonido. La ventana lo avisa.
- Si el micrófono ya llega saturado, ningún efecto lo arregla. La ventana lo avisa.
- Con el PC al máximo puede haber microcortes, y el retardo crece hasta 35 ms.
- No elimina a otras personas que hablen cerca.
- Sin firma: Windows puede advertirte la primera vez. Descárgalo solo desde esta página.

## Problemas frecuentes
| Problema | Prueba |
|---|---|
| Nadie me oye | ¿Está encendido y sin silenciar? ¿Discord usa *VoiceGG - Microphone* como entrada? |
| No oigo el PC | Windows lo mandó al cable. La ventana ofrece arreglarlo con un clic |
| "No se puede usar el micro" | Permite las apps de escritorio en Configuración > Privacidad > Micrófono |
| Hay cortes | Ajustes > Acerca de muestra cuántos. Cierra programas pesados y mira si siguen subiendo |

## Privacidad
Sin grabaciones, cuentas ni telemetría. La app usa internet en dos casos, ambos elegidos por ti: descargar VB-CABLE, y
preguntar a GitHub por versiones nuevas si lo activas (viene apagado).

## Compilar
Rust 1.90 o posterior y las herramientas MSVC: `cargo build --release`. Pruebas: `cargo test --workspace`.
Pruebas reales: [docs/TESTING.es.md](docs/TESTING.es.md).

## Licencias
VoiceGG es MIT; ver también [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). VB-CABLE es una aplicación de VB-Audio, de
www.vb-cable.com. **VB-CABLE es donationware: toda aportación es bienvenida.** El uso profesional necesita
[licencia](https://vb-audio.com/Services/licensing.htm).

## ⚖️ Descargo de responsabilidad
VoiceGG es un proyecto experimental, educativo y sin ánimo de lucro, hecho por aficionados. No está afiliado a SteelSeries,
Discord ni VB-Audio, ni cuenta con su respaldo. SteelSeries, SteelSeries GG, Sonar y ClearCast, junto con sus programas,
modelos y marcas, pertenecen a SteelSeries ApS y sus filiales. VB-CABLE pertenece a VB-Audio. Este repositorio no
incluye archivos de SteelSeries.
