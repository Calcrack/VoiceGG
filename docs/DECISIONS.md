# Decisiones

1. **Dos procesos.** `voicegg-engine` (audio, sin ventana) y una interfaz que se abre y se cierra.
   Un fallo gráfico no puede cortar el audio y la ventana cerrada no consume nada.
2. **Estado derivado de hechos** (`state.rs`). No se asigna a mano, así que no puede mentir. Una
   prueba recorre todas las combinaciones y exige silencio salvo procesado o bypass explícito.
3. **Silencio sin fuga.** Al fallar, la salida decae desde la última muestra enviada; no se
   mezcla audio nuevo ni durante el fundido.
4. **Windows remuestrea la entrada** a 48 kHz mono (`AUTOCONVERTPCM`). Evita Rubato por ahora.
5. **Tubería con nombre y JSON por líneas.** Local, sin puertos de red; su nombre es también el
   bloqueo de instancia única.
6. **Pocos crates.** Tres en lugar de los trece propuestos; se dividirán si hace falta.
7. **`AUDCLNT_STREAMFLAGS_PREVENT_LOOPBACK_CAPTURE` no existe** en el SDK 10.0.26100, aunque se
   propuso antes. La voz duplicada se evita no reproduciendo la voz en ningún dispositivo.
8. **La ventana sigue en eframe con OpenGL.** Es lo que menos memoria gastó de lo medido dentro de
   eframe. El diseño y sus reglas están en `DESIGN.md`.
9. **Un solo entorno de ONNX Runtime**, compartido y vivo todo el proceso: `ort` no permite crear otro.
   Con uno por carga, la segunda importación fallaba siempre.
10. **Escucharse es en vivo y vive en el motor**: la voz no cruza la tubería ni se graba. Sustituye a una
    comparación grabada que el usuario descartó.
11. **El instalador no lleva el modelo ni VB-CABLE.** La app los consigue con permiso del usuario.
12. **Los paquetes se compilan aparte** con `--remap-path-prefix`, para no llevar carpetas personales.
13. **El error de reloj que se aprende tiene un tope de 0,05 %.** Con 0,2 %, un rato de PC saturado se tomaba por error de
    reloj y el colchón se vaciaba cada 7-15 s durante minutos. Una prueba lo reproduce.
14. **El colchón de salida se adapta (25-60 ms)** en vez de fijarse alto: el retardo extra solo lo paga quien lo necesita.
15. **Los avisos de versión viven en la ventana**, con permiso y sin descargar. El motor no usa internet.
16. **Modelos abiertos dentro del programa** (`crates/open-models`, 5 MB). Sin Sonar, la app ya funciona. Solo se carga
    en memoria el elegido, y nunca se cambia de modelo sin que el usuario lo pida.
17. **Los efectos van después de la IA y solo sobre la voz limpia.** La original no se toca. En reposo no se ejecutan. El
    compresor no levanta las pausas, y un limitador fija el máximo en -1 dB.
18. **"Ayudar a la IA si hablo bajo" es opcional con Sonar** y permanente en los modelos incluidos. Voz perdida por Sonar con
    pico 0,01: teclado 28 % → 16 %, aspiradora 35 % → 25 %. Con volumen normal no cambia casi nada.
19. **La CPU mostrada es tiempo dentro del modelo entre todos los núcleos**, como el Administrador de tareas. Es aproximada:
    si Windows interrumpe el hilo, sube.
20. **El cable se reconoce por el identificador de su controlador**, no por el nombre. Así Windows puede mostrar solo
    "VoiceGG - Microphone (VoiceGG)". Los paréntesis los pone Windows. El crédito a VB-CABLE sigue en la app y los README.
21. **El atajo solo se reserva con VoiceGG activado.** No se aceptan letras sueltas, ni F12, que Windows guarda para depurar.
22. **Fast S se elimina.** Con `faster-enhancer.c`, Fast M cuesta parecido y pierde menos voz. Quien lo tuviera pasa a Fast M.
23. **`faster-enhancer.c` va en el repositorio ya compilado** (`crates/open-models/faster-enhancer`): MSVC no puede
    compilarlo. `build.sh` lo rehace byte a byte. Su entrada original admitía un solo modelo y cambiaba el modo de coma flotante
    del hilo; `voicegg.c` la sustituye. Sin AVX2 se usa ONNX Runtime con los mismos pesos.
24. **El filtro de graves va después de la IA.** Con golpes de mesa: 8,8 dB de SI-SDR después, 8,2 antes, -1,9 sin él.
25. **Sin ganancia de entrada ni expansor.** La ganancia no arregla un micro saturado, y para voz baja ya está la ayuda a la
    IA, que se deshace a la salida. El expansor repite lo que hace el modelo y puede comerse palabras.
26. **Tres perfiles, porque se miden.** Con ruido de juego y la misma energía de voz, ESTOI: sin efectos 0,299; Gaming 0,366;
    Stream 0,343. No tocan el volumen.
27. **El silencio se guarda.** Antes, cerrar y abrir VoiceGG reactivaba el micro.
28. **Los audífonos elegidos para Escucharme no se sustituyen**: si no están, avisa. Nunca suena por otro sitio.
29. **Ajustes en tres apartados.** El atajo va en General: un apartado con un solo control sobraba.
30. **El nivel automático empieza abajo y baja de golpe.** Antes, un micro flojo perdía media voz los primeros segundos, y
    un grito tras un silencio entraba saturado al modelo.
31. **Cada modelo tiene sus memorias de trabajo.** El motor en C las compartía y cargar un modelo frenaba al que sonaba:
    máximo de 197 ms por bloque, ahora 13 ms. La salida es idéntica bit a bit.
32. **Cambiar de modelo no reabre nada.** El nuevo escucha 200 ms y se funde en 20 ms (`relay.rs`).
33. **El retardo se mide dentro del motor** con las marcas de tiempo de Windows, y `examples/latency.rs` mide la cadena local
    entera, cable virtual incluido.
34. **FastEnhancer S vuelve, solo para procesadores sin AVX2.** Sustituye a la decisión 22 en esos equipos.
35. **Sin perfiles Rendimiento/Equilibrado/Calidad** hasta medir en un equipo modesto.
36. **Sin expansor ni ganancia manual** (cifras en `MODEL_COMPARISON.md`).
37. **Probar un perfil no borra tus ajustes:** se guardan como "Mío".
38. **Si Windows devuelve su paréntesis al micrófono virtual, se vuelve a poner el nuestro** al arrancar. Visto tras un reinicio.
