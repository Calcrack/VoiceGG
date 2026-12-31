# Pruebas reales

[English](TESTING.md). Necesitan una persona, un micrófono y a veces otra persona que escuche. Anota versión, fecha y
resultado. Durante las pruebas largas deja corriendo `python tests/soak.py <minutos> registro.csv`: solo lee contadores,
no graba audio.

| N.º | Prueba | Pasos | Pasa si |
|---|---|---|---|
| 1 | Llamada de Discord | 10 min con otra persona; teclea y mueve el ratón | Te entiende, sin ruido ni cortes |
| 2 | Intensidad | En la llamada, pasa de 0 a 100 y cambia Con IA/Sin IA | El cambio se oye sin chasquidos |
| 3 | Pantalla con sonido | Transmite un juego o video y habla | La otra persona te oye **una** sola vez |
| 4 | Escucharme y transmitir | Actívalo mientras transmites con sonido | Aparece el aviso; al apagarlo desaparece el eco |
| 5 | OBS | Añade *VoiceGG - Microphone* como entrada y graba 5 min | Voz limpia y sincronizada con la imagen |
| 6 | Desconectar el micro | Quítalo 10 s en plena llamada y vuelve a ponerlo | Silencio al quitarlo; vuelve solo en menos de 10 s |
| 7 | Cambiar de audífonos | Cambia la salida de Windows con "Escucharme" activo | No se cae y nadie oye el sonido del PC |
| 8 | Suspensión | Suspende 5 min con el motor activo | Al volver limpia de nuevo sin tocar nada |
| 9 | Reinicio | Activa "Iniciar con Windows" y reinicia | Icono junto al reloj y estado anterior, sin ventana |
| 10 | Explorador | Reinicia el Explorador de Windows | El icono vuelve a aparecer |
| 11 | Juego exigente | 60 min con llamada y `soak.py` | Menos de 1 corte por minuto y ninguno tras cerrar el juego |
| 12 | Uso prolongado | 24 h activo con `soak.py` | La memoria no crece más de 10 MB y sigue limpiando |
| 13 | Instalar VB-CABLE | En un PC sin él, desde la app | Se instala y el sonido del PC sigue en tus altavoces |
| 14 | Windows 10 | Pruebas 1, 3 y 9 | Igual que en Windows 11 |
| 15 | Lector de pantalla | Narrador: activar, silenciar y Ajustes | Se puede usar sin mirar |

## Retardo de punta a punta
Con VoiceGG encendido: `cargo run --release -p voicegg-windows --example latency`, y habla o da palmadas durante 20 s
(para palmadas, pon *Sin IA*). Mide desde tu micrófono hasta el micrófono virtual. No incluye Discord ni la red.
