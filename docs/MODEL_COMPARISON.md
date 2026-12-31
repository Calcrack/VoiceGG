# Comparación de modelos de limpieza de voz (29-12-2026)

**Estado: la app ofrece Sonar, FastEnhancer M y Tono 9 (experimental).** Lo vigente es la sección "Auditoría"; lo demás es
el historial que llevó hasta ella, y algunas notas de entonces quedaron corregidas aquí.

## Validación (31-12-2026): lo vigente
Mismas 108 escenas, motor en C y nivel automático corregido (ver más abajo). Se separa cada salida en voz conservada, ruido
que queda y artefactos proyectando sobre la voz y el ruido originales, por bandas y tramos de 160 ms.

| Modelo | Ruido hablando | Ruido en pausas | Artefactos | Voz perdida | Finales perdidos | STOI | DNSMOS |
|---|---|---|---|---|---|---|---|
| Sonar | -23,3 dB | **-46,7 dB** | -20,8 dB | 17,2 % | 20,1 % | 88,1 | 2,91 |
| FastEnhancer M | **-23,8 dB** | -39,9 dB | -21,9 dB | 14,0 % | 18,2 % | 90,0 | 2,88 |
| Medium v9 | -22,4 dB | -43,1 dB | **-23,3 dB** | **13,8 %** | **17,0 %** | **91,1** | 2,93 |
| Tono 9 | -23,0 dB | -45,8 dB | -21,6 dB | 15,7 % | 18,6 % | 90,0 | 2,92 |

Voz perdida por tipo: susurro Sonar 76 %, M **54 %**, Medium v9 69 %, Tono 9 75 %. Voz lejana Sonar 36 %, M 40 %, Medium v9
**24 %**, Tono 9 31 %.

Palabras mal reconocidas (905, faster-whisper): Sonar 12,5 %, Medium v9 10,4 %, M 10,9 %, Tono 9 11,0 %. **El 8,5 % de
Medium v9 que aparece más abajo era con ONNX; con el motor que se usa, su ventaja en palabras desaparece.**

Diferencias con intervalo del 95 % por remuestreo de escenas:
- **Medium v9 frente a M:** pausas 3,2 dB más calladas y menos artefactos (1,4 dB); 1,3 dB más de ruido mientras hablas.
  La voz perdida no se distingue.
- **Medium v9 frente a Tono 9:** menos artefactos, menos voz y finales perdidos; Tono 9 deja las pausas 2,7 dB más calladas.

**Silencios largos** (3 s de voz y 12 s callado con ruido), que se parecen más a una partida: Sonar -66 dB, Tono 9 -99 dB,
Medium v9 -55 dB y M -47 dB respecto a la voz. Tono 9 y Sonar pierden el 26 % y el 57 % de un susurro dicho justo después de
voz normal; M y Medium v9, nada.

**Decisión: todavía no se sustituye ninguno.** Medium v9 entra como experimental. Gana a Tono 9 en casi todo, pero no en lo
único que justifica a Tono 9, el silencio total. Frente a M, pierde más susurros y antes limpiaba peor los ladridos. Se
decide con el micro del usuario y **uno de los tres se irá**.

**El "93 %" y el "80 %" de voz lejana** eran dos ejecuciones distintas: 93 % con ONNX y 80 % con el motor en C, ambas sobre
46 palabras, donde 6 palabras son 13 puntos. No sirven para comparar modelos.

**Expansor descendente: descartado.** En las escenas no cambia nada (M, pausas -39,4 a -39,6 dB). En silencios largos lleva M
de -47 a -51 dB en el ajuste más fuerte, sin tocar teclado ni ruidos repentinos.

**Ganancia de entrada: basta con la automática.** Voz perdida según el pico del micrófono, en dBFS:

| | -3 | -12 | -24 | -36 | -46 |
|---|---|---|---|---|---|
| Sonar sin ayuda | 2,1 % | 2,3 % | 2,8 % | 16,8 % | 48,1 % |
| Sonar con ayuda automática | 3,2 % | 3,8 % | 3,1 % | 2,6 % | 2,6 % |

El nivel automático empezaba suponiendo una voz fuerte y tardaba segundos en subir: con M perdía un 54 % a -36 dBFS. Ahora
empieza abajo y pierde un 2,5 %. Una ganancia manual ideal da lo mismo, así que no se añade.

## Auditoría: por qué Sonar gustaba más en uso real
108 escenas: 6 voces en español (Colombia y Chile, [SLR71/72](https://www.openslr.org/72/)), 4 actores de
[EARS](https://github.com/facebookresearch/ears_dataset) (susurro, grito, canto, voz lejana) y ruidos de ESC-50. **La música y el
ventilador son sintéticos, y no hay ruido de mando.** Se repite con `tests/bench`. Medias:

| Modelo | Voz perdida | Ruido en pausas | STOI | SI-SDR | DNSMOS OVR | Palabras mal reconocidas |
|---|---|---|---|---|---|---|
| Sin limpiar | - | -16,4 dB | 82,7 | - | - | - |
| Sonar | 10,8 % | **-48,7 dB** | 88,1 | 12,3 | 2,91 | 12,5 % |
| FastEnhancer M (ONNX) | 7,8 % | -39,7 dB | 90,2 | 14,9 | 2,89 | 10,5 % |
| FastEnhancer M (C, el que se usa) | 8,6 % | -39,9 dB | 90,1 | 13,8 | 2,89 | 10,4 % |
| Tono 9 | 9,0 % | -45,6 dB | 90,4 | 13,7 | 2,93 | 9,3 % |
| medium-speech-v9 | 7,8 % | -42,5 dB | 91,2 | 14,9 | 2,93 | **8,5 %** |
| rts | 9,8 % | -42,0 dB | 89,6 | | | |
| FastEnhancer S / B / T | 9,7 / 9,5 / 11,4 % | -39,9 / -37,8 / -33,2 dB | 87,9 / 86,4 / 84,5 | | | |
| GigaEdge quality48 / hybrid | 1,0 / 1,0 % | -27,9 / -27,8 dB | 89,8 / 90,2 | | | |

"Palabras mal reconocidas" compara lo que entiende faster-whisper en la voz limpia y en la procesada (905 palabras).

- **Hipótesis que encaja con los datos:** en un clip corto se nota la voz, y ahí gana Fast M. En horas de uso se notan las
  pausas, y Sonar las deja 9 dB más calladas (33 dB más con música, 20 con ruidos repentinos). Falta confirmarlo de oído.
- Voz susurrada perdida: Sonar 72 %, Tono 9 69 %, Fast M 48 %. Cantada: Sonar 11 %, Fast M 3 %.
- Voz lejana: Fast M falla más (33 %) que Sonar (28 %) y Tono 9 (17 %); en palabras, 93 % frente a 50 % de Sonar.
- **medium-speech-v9 es el candidato** a sustituir a Fast M. No se añade: falta oírlo, y antes salió peor con perros.

### Motor en C
[faster-enhancer.c](https://github.com/kdrkdrkdr/faster-enhancer.c) con los pesos de Fast M, en un Ryzen 7 5700X (AVX2):

| | ONNX Runtime | C |
|---|---|---|
| Por 10 ms de audio, sin parar | 2,47 ms | 1,08 ms |
| Al ritmo del micrófono | 3,39 ms | 1,45 ms |
| Memoria del modelo | 12,2 MB | 1,4 MB |

Aquí son 2,3 veces, no las 3,3 que anuncia su autor. Suena casi igual: diferencia de -37 dB en voz, y -26 dB en la mezcla
más difícil. No se midió en procesadores modestos ni con AVX-VNNI o AVX-512.

### Licencias
- **FastEnhancer:** código MIT. De los pesos, sus autores dicen que parte de los datos no permite uso comercial, y que
  usarlos así es "at their own risk". Alcanza a Tono 9 y a la versión en C. Donde abajo pone "MIT", vale solo para el código.
- **Sonar:** propietario. Solo con el archivo del propio usuario; no se reparte.
- **RE-USE** y **HarmoChrono:** no comerciales, descartados. **ASPEN:** sin código ni pesos publicados.

## Cómo se midió
- 88 mezclas a 48 kHz: 40 pares de VoiceBank-DEMAND, y 8 voces con teclado, ratón, aspiradora, perro u otra
  persona a 5 dB, más 8 sin ruido. Los ruidos son de ESC-50 (CC BY-NC: solo para medir aquí, no se reparte).
- SI-SDR y STOI comparan con la voz limpia original. DNSMOS OVR estima la nota que pondría una persona (1-5).
- CPU: tiempo de procesador por cada 10 ms de audio, un núcleo de un Ryzen 7 5700X, 50 s.
- Retardo: medido por correlación. A todos se suma además un bloque (10 ms, o 10,7 en Sonar).
- PESQ no se pudo instalar. Son pocas muestras y en inglés: diferencias de 0,1 en DNSMOS o 1 dB no deciden nada.

## Resultados
Cada celda: SI-SDR en dB / STOI en % / DNSMOS OVR. Más es mejor.

| Modelo | Ambiente | Teclado | Ratón | Aspiradora | Perro | Otra voz | Voz limpia |
|---|---|---|---|---|---|---|---|
| Sin limpiar | 8,4 / 86,9 / 2,31 | 5,0 / 81,0 / 2,33 | 5,0 / 88,6 / 2,70 | 5,0 / 81,9 / 1,62 | 5,0 / 89,7 / 2,76 | 4,9 / 86,4 / 2,92 | - |
| Sonar (actual) | 17,7 / 88,0 / 2,95 | 17,2 / 89,2 / 3,13 | 17,3 / 91,2 / 3,26 | 13,1 / 85,1 / 2,86 | 14,4 / 88,8 / 3,17 | 4,9 / 82,4 / 2,96 | 23,2 / 93,9 / 3,35 |
| DeepFilterNet3 | 17,8 / 91,4 / 3,03 | 17,4 / 93,1 / 3,19 | 18,2 / 95,1 / 3,20 | 14,7 / 89,3 / 2,99 | 17,1 / 95,3 / 3,16 | 7,6 / 88,7 / 2,96 | 36,6 / 99,9 / 3,30 |
| DeepFilterNet3 LL | 17,0 / 91,2 / 3,09 | 17,0 / 91,8 / 3,22 | 18,4 / 95,1 / 3,25 | 14,8 / 89,9 / 3,12 | 18,2 / 95,4 / 3,20 | 5,1 / 86,6 / 2,82 | 17,0 / 97,4 / 3,27 |
| DPDFNet2 48k | 18,5 / 91,0 / 2,97 | 17,5 / 93,6 / 3,22 | 17,6 / 96,1 / 3,24 | 14,8 / 89,8 / 3,00 | 16,8 / 94,9 / 3,15 | 7,8 / 88,3 / 3,07 | 21,3 / 98,0 / 3,34 |
| DPDFNet8 48k | 18,6 / 90,2 / 3,01 | 17,7 / 93,1 / 3,17 | 18,0 / 95,6 / 3,17 | 15,0 / 90,1 / 3,06 | 16,9 / 94,7 / 3,06 | 8,0 / 87,7 / 3,14 | 21,3 / 96,4 / 3,35 |
| PureVox V4 | 14,0 / 87,7 / 2,65 | 16,9 / 90,6 / 3,06 | 16,8 / 93,3 / 3,10 | 13,3 / 85,6 / 2,77 | 8,5 / 91,7 / 2,90 | 5,2 / 86,0 / 2,95 | 51,4 / 99,5 / 3,30 |
| RNNoise | 11,7 / 87,2 / 2,81 | 13,0 / 87,1 / 3,15 | 13,0 / 90,3 / 3,13 | 10,2 / 85,6 / 2,93 | 11,8 / 87,3 / 3,12 | 4,5 / 80,4 / 2,79 | 15,2 / 91,6 / 3,22 |

| Modelo | CPU por 10 ms | Retardo | Archivos | Licencia de código y pesos |
|---|---|---|---|---|
| Sonar | 0,85 ms | 10,7 ms | - | **Propietaria.** Solo uso personal; no se puede repartir |
| DeepFilterNet3 | 0,70 ms | 30 ms | 8 MB | MIT o Apache-2.0 |
| DeepFilterNet3 LL | 2,35 ms | 10 ms | 36 MB | MIT o Apache-2.0 |
| DPDFNet2 / DPDFNet8 | 2,06 / 5,28 ms | 50 ms | 10 / 15 MB | Apache-2.0 |
| PureVox V4 | sin aislar | 30 ms (según el autor) | 7 MB | Apache-2.0 |
| RNNoise | 0,59 ms | 20 ms | menos de 1 MB | BSD de 3 cláusulas |

Fuentes: [DeepFilterNet](https://github.com/Rikorose/DeepFilterNet) · [DPDFNet](https://huggingface.co/Ceva-IP/DPDFNet) ·
[PureVox](https://github.com/antomanc/purevox) · [RNNoise](https://github.com/xiph/rnnoise).

## Escucha a ciegas, primera ronda
Una persona, 8 escenas, nota de 1 a 5. Notas corregidas por ella después de ver qué modelo era cada letra, así que
esta versión ya no es del todo a ciegas.

| Modelo | Nota |
|---|---|
| DPDFNet8 | 4,50 |
| DPDFNet2 | 4,50 |
| Sonar | 4,00 |
| DeepFilterNet3 | 3,75 |
| RNNoise | 3,63 |
| PureVox V4 | 2,88 |
| DeepFilterNet3 LL | 2,75 |

Los DPDFNet ganaron, pero el usuario no acepta su retardo (50 ms) ni su CPU. Se buscó algo tan ligero como Sonar.

## Segunda búsqueda: modelos ligeros
Mismas 88 muestras. SI-SDR / STOI / DNSMOS OVR. "Retardo total" ya incluye el bloque.

| Modelo | Ambiente | Teclado | Ratón | Aspiradora | Perro | Otra voz | Voz limpia | Retardo total | CPU por 10 ms |
|---|---|---|---|---|---|---|---|---|---|
| Sonar (actual) | 17,7 / 88,0 / 2,95 | 17,2 / 89,2 / 3,13 | 17,3 / 91,2 / 3,26 | 13,1 / 85,1 / 2,86 | 14,4 / 88,8 / 3,17 | 4,9 / 82,4 / 2,96 | 23,2 / 93,9 / 3,35 | 21 ms | 0,71 ms |
| **FastEnhancer S** | 16,2 / 91,2 / 2,93 | 17,4 / 93,6 / 3,10 | 17,6 / 95,2 / 3,13 | 14,5 / 87,7 / 2,98 | 10,9 / 93,3 / 3,02 | 5,0 / 86,0 / 2,95 | 54,7 / 100 / 3,30 | 21 ms | 0,80 ms |
| FastEnhancer M | 18,3 / 92,2 / 2,98 | 18,5 / 93,9 / 3,18 | 17,6 / 96,3 / 3,22 | 15,8 / 88,6 / 3,03 | 12,5 / 94,0 / 3,15 | 5,4 / 87,3 / 3,02 | 58,4 / 100 / 3,30 | 21 ms | 2,43 ms |
| FastEnhancer B | 16,1 / 90,5 / 2,86 | 16,3 / 93,0 / 3,09 | 16,8 / 95,1 / 3,14 | 13,8 / 87,0 / 2,93 | 10,6 / 92,4 / 2,96 | 5,1 / 86,7 / 2,95 | 53,3 / 100 / 3,29 | 21 ms | 0,60 ms |
| lightweight-denoise-48k | 15,5 / 88,1 / 2,71 | 17,1 / 92,0 / 3,13 | 17,7 / 93,8 / 3,14 | 13,1 / 86,6 / 2,76 | 14,1 / 93,2 / 3,01 | 4,9 / 84,4 / 2,97 | 30,6 / 98,6 / 3,33 | 20 ms | 1,05 ms |
| GigaEdge quality48 | 16,4 / 89,8 / 2,71 | 16,4 / 91,4 / 2,92 | 15,8 / 93,9 / 3,11 | 13,5 / 87,2 / 2,46 | 10,1 / 91,9 / 3,04 | 6,4 / 87,9 / 3,03 | 29,1 / 99,6 / 3,30 | 32 ms | 0,41 ms |
| GigaEdge hybrid48 | 16,8 / 89,8 / 2,83 | 16,7 / 90,9 / 3,04 | 16,1 / 94,2 / 3,15 | 14,0 / 87,6 / 2,62 | 10,2 / 91,1 / 3,10 | 6,5 / 87,9 / 3,06 | 28,7 / 99,5 / 3,31 | 32 ms | 0,93 ms |

- [FastEnhancer](https://github.com/aask1357/fastenhancer), [lightweight-denoise-48k](https://github.com/a2heng/lightweight-denoise-48k)
  y [GigaEdge Enhance](https://github.com/salute-developers/giga-edge-enhance) se publican con licencia MIT.
- **FastEnhancer S es el candidato:** retardo y CPU como Sonar, bloque de 512 como el suyo y casi no toca la voz limpia.
  Quita peor los ladridos. Sus autores usaron las muestras de "Ambiente" para validar: ahí puede salir favorecido.
- FastEnhancer L cuesta 7,67 ms y no se evaluó. Descartados: HarmoChrono (pesos no comerciales), LaCo-SENet y VoxLock
  (16 kHz), RE-USE en vivo (pesos no comerciales) y fast-dpdfnet (su gran ahorro exige bloques de 40-100 ms).

## Ronda final a ciegas
La misma persona, 8 escenas nuevas, 5 modelos.

| Modelo | Nota |
|---|---|
| FastEnhancer M | 4,63 |
| DPDFNet2 | 4,63 |
| Sonar | 4,38 |
| FastEnhancer S | 4,25 |
| lightweight-denoise-48k | 3,88 |

FastEnhancer M empata con el mejor y conserva el retardo de Sonar, a cambio de unas 3 veces su CPU. S queda a un solo
punto de Sonar sumando las 8 escenas, con una CPU parecida. Son diferencias pequeñas para una sola persona.

La integración en Rust da el mismo audio que se escuchó: diferencia máxima de 0,002 sobre 1 en 6 muestras.

## Prueba real y tercera búsqueda (29-12-2026)
Con su propio micro, el usuario **sigue prefiriendo Sonar con mucha diferencia**. A favor de Fast M: conserva sus voces
agudas. Las pruebas a ciegas usaban grabaciones ajenas y no lo predijeron.

Momentos con voz que pierden más de 10 dB (8 voces con el tono subido, limpia / con teclado):

| Modelo | Normal | x1,5 | x2 | x2,5 | x3 |
|---|---|---|---|---|---|
| Sonar | 11 / 15 % | 15 / 17 % | 44 / 28 % | 52 / 45 % | 92 / 62 % |
| Fast M | 0 / 5 % | 1 / 10 % | 10 / 12 % | 11 / 12 % | 8 / 13 % |
| Tono 9 | 0 / 10 % | 7 / 12 % | 12 / 14 % | 12 / 13 % | 24 / 28 % |

Fast M perdía más voz cuanto más bajo entraba el micro. Ahora los modelos incluidos reciben un nivel estable y se
devuelve el original. Voz perdida por Fast M con pico 0,03: teclado 8 % → 4 %, aspiradora 16 % → 7 %; con 0,01: 15 % → 10 %
y 26 % → 19 %.

- **[Tono 9](https://huggingface.co/melser/fastenhancer-students-onnx)** (MIT): añadido. Mismo diseño y retardo que Fast M,
  entrenado para imitar a Voice Isolator. Es el que menos ruido deja en las pausas. Peor que Sonar con ladridos.
- **[Voice Isolator en vivo](https://huggingface.co/inworld/voice-isolator)** (Apache-2.0): la exportación ONNX probada no
  llega a tiempo real. Por cada 40 ms necesita 337 ms en CPU (2 hilos) y 171 ms en una RTX 5060 con DirectML. No se
  probó la versión oficial con CUDA.
- Otros Students medidos y no añadidos: `medium-speech-v9` (peor con perros), `rts` (deja más ruido) y `small`.
- **NVIDIA AFX:** la descarga exige cuenta de NVIDIA. No se probó.
- Descartados por 16 o 24 kHz: Alkove Focus, voice-isolator-cpu, Klyra.

## Antes de sustituir nada
1. Escucha con el propio micro del usuario.
2. `NoiseModel` ya admite cualquiera: bloque y retardo declarados, 48 kHz mono. No hace falta tocar el resto.
3. Comprobar el origen de los datos de entrenamiento y repetir estas medidas con la integración en Rust.
