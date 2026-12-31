# Diseño de VoiceGG

Los valores viven en `apps/voicegg/src/theme.rs`. Si algo de aquí no coincide, manda el código.

## Idea: el horizonte
Quien abre VoiceGG está a punto de hablar, o en plena llamada. Quiere saber una cosa: ¿me oyen bien?
La ventana es el recorrido de su voz, de arriba abajo: entra el micro, una línea, sale hacia Discord.
La señal se dibuja reflejada en esa línea. **Lo que la cruza es lo que oyen los demás.** El ruido que
quita la IA se ve porque se queda arriba. El trazo es a la vez medidor y comparación antes/después.

Se descartaron: *Cinta* (papel y rótulos: nostálgica, no transmite velocidad) y *Patchbay* (nodos y
cables: mucho espacio para un solo micro). De las referencias se tomaron principios, no formas:
ruta de izquierda a derecha (Wave Link), un gesto principal (Krisp), poco ruido visual y jerarquía
por peso (Linear), ajustes escaneables (PowerToys), la señal como centro (RX, Pro-Q).

## Reglas
1. Cada columna del trazo es una lectura real del motor. Sin suavizar, sin relleno, sin demo.
2. Un solo acento, `clear`: voz limpia, acción principal, selección y foco. Nada más.
3. El color nunca va solo: titular, icono y forma del trazo dicen lo mismo.
4. Una acción principal como mucho. Con todo en marcha no hay ninguna: no hay nada que hacer.
5. Cada problema dice qué pasa, qué significa y, si existe, trae el botón que lo resuelve.
6. Sin tarjetas, degradados ni sombras. Agrupan el espacio y el cambio de tono.
7. Nada se mueve si nada cambia. Tapada o minimizada, la ventana no se repinta.

## Tokens
| Nombre | Oscuro | Claro | Uso |
|---|---|---|---|
| `bench` | #171A1B | #F0F2F0 | Ventana |
| `bed` | #0E1011 | #E1E5E2 | Hundido: trazo, carriles |
| `key` / `key_hover` | #262B2D / #30373A | #FFFFFF / #F7FAF8 | Lo que se pulsa |
| `edge` | #3A4245 | #BDC5C1 | Bordes y la línea |
| `ink` / `dim` | #ECF0EE / #A2ACAA | #151E1C / #4A5552 | Texto / texto secundario |
| `raw` | #8B9694 | #6C7774 | Sonido tal como entra |
| `clear` / `on_clear` | #7FD6C2 / #0A1F1B | #0A6B5C / #FFFFFF | Voz limpia y acento |
| `lamp` | #F2B65C | #7D4A00 | Atención |
| `fault` | #F58B7A | #A92C1B | Impide trabajar |

Una prueba exige contraste 4,5:1 en texto y 3:1 en el trazo, en los dos temas.

- **Letra:** Bahnschrift, la DIN de Windows, rotulación de instrumentos. Se lee del sistema, no se
  distribuye; sin ella se usa la de egui. Pesos 400 y 600. Tamaños 27, 17, 15 y 13.
- **Espacio:** 4, 8, 20. Margen lateral 20; solo el trazo toca los bordes.
- **Tamaños:** controles 34, acción principal 44, radio 5. Ventana 380 x 676, mínimo 340 x 420.
- **Interruptor:** 38 x 20, toda la fila se pulsa. Solo para lo que se aplica al momento.
- **Botón encendido:** `toggle_key`, borde `clear` mientras dura lo que empezó.
- **Sin barras de desplazamiento.** En la ventana normal todo cabe: el trazo va de 136 a 72 de alto.
- **Páginas secundarias:** flecha y título (`page_title`); Escape vuelve.
- **Iconos:** rejilla de 16, trazo 1,5, dibujados en `widgets.rs`. Siempre con nombre accesible.
- **Estados:** encima `key_hover`; pulsado, borde `clear`; foco, anillo `clear` de 2.
- **Movimiento:** 0,12 s y solo al cambiar algo.

## Logotipo
Tres barras sobre la línea; debajo, solo lo que pasa. Limpiando: una. Original: tres. En silencio:
ninguna. Es el mismo en la ventana y en la bandeja (`voicegg-core/src/icon.rs`).

## Textos
Español e inglés, juntos en el código. Frases cortas, de tú. El botón dice lo que hace.

## Revisar un cambio
    cargo test -p voicegg
    VOICEGG_SHOTS=dir cargo test -p voicegg render -- --ignored
Mirar las imágenes en los dos temas. `VOICEGG_TRACE` acepta un archivo con líneas "entrada salida".
