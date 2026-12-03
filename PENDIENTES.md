# Pendientes

Lista de trabajo pendiente del fork. Cuando algo se termine, se quita de aquí y se menciona en el commit.

## Por validar en el juego (`avance/v0.3.0`)

Pruebas pendientes para la próxima sesión: daño nuevo, críticos/fallos/paradas, habilidades de los monstruos y que ya no se queden congelados.

- [ ] **Kawari actualizado a la versión 7.58h1 del juego (2026.11.25)** con los cambios del proyecto original. Comprobar que el cliente actualizado entra y carga la zona.
- [ ] Cambiar a Middle La Noscea mientras se genera su navmesh ya no tumba el servidor.
- [ ] El autoataque no golpea fuera de alcance ni de espaldas, y se apaga al morir el objetivo.
- [ ] **Los monstruos se quedan quietos y no se pueden usar habilidades** (el jugador sí se mueve), es decir, el bucle del servidor se detiene. Ya no es el bloqueo entre el tick y los mensajes (ahora corren en la misma tarea). Falta la línea `WATCHDOG` del vigilante detallado para saber en qué paso se queda.
- [ ] Ya no aparece `desynced with the client's Oodle state` en combate (búfer de paquetes en la conexión de juego).
- [ ] Quitar el vigilante temporal (`servers/world/src/server/watchdog.rs`) cuando se confirme lo anterior.

## Misiones

- [ ] **PRIORIDAD: cadena inicial de Limsa Lominsa hasta el aetheryte.** Según la captura de retail (`kawari-capture-dump ... events`):
  - [ ] *Close to Home* para Marauder (108) ya implementada, por validar: tras aceptarla (secuencia 1) hay que sintonizar el aetheryte de la plaza (escenas 2 y 3), hablar con el siguiente NPC (escenas 4 y 5), hablar con Blauthota (escena 6, pasa a la secuencia 255) y volver a informar (escena 7, termina la misión). Variables y avisos copiados de retail.
  - [ ] Fragmentos del aethernet: la primera vez solo sintonizan (escena 3) y el menú sale desde la segunda vez, como en retail. Por validar.
  - [ ] Misión 111 (opcional, se hace en medio): hablar con un NPC (escena 0, acepta; escena 1), con otro (escena 2, secuencia 2), con 6 NPC seguidos (escenas 3-14, la variable A cuenta de 1 a 6, B = A×16 y F va acumulando bits 80, C0, E0, F0, F8; al sexto pasa a secuencia 255 con variables 00 60 00 00 00 00) y con un último NPC (escenas 16 y 17, termina). Falta su nombre interno para crear el script: aparece en el log del servidor (`Failed to load events/quest/001/...`) al hablar con el NPC que la ofrece.
  - [ ] *Close to Home* para Arcanist (109): igual que la de Marauder pero con otros NPC; hace falta una captura.
- [ ] **Siguiente misión del Marauder** (`ClsExc050_00313`, id 313) no tiene script. Wyrnzoen la ofrece, pero el servidor la ignora.

## Combate

- [ ] **Números de daño en pantalla.** El servidor envía `ActionEffect` con el daño y la vida baja, pero el cliente no muestra los números (ni del jugador ni del monstruo). Probablemente algún campo del paquete no coincide con el cliente 7.x. Hace falta una referencia (captura o estructura documentada) antes de cambiarlo.
- [ ] **Validar el daño nuevo en el juego** (fórmula de la comunidad en `servers/world/src/zone_connection/stats.rs`, ajustada a una captura de retail). Esperado con Marauder nivel 3-4 y Weathered War Axe: autoataque 9-11, Heavy Swing 15-17, Maim 10 (28-29 en combo), monstruos de nivel 2 pegando 2-4.
  - Las estadísticas principales ahora parten de "level main" (`level_main_stat`), no de `BaseSpeed` (que es la base de las secundarias). Comprobar en la ventana de personaje: a nivel 4, Marauder debería tener unos 27 de fuerza base.
  - Pendiente: críticos y golpes directos, daño mágico y curas, y calibrar con capturas de más nivel (modificador de poder de ataque, daño de los monstruos, que ahora usan "daño de arma" = su nivel).
- [ ] **Vida de los monstruos.** Sale de una tabla con datos de retail (`enemy_hp_from_retail` en `servers/world/src/server/actor.rs`) para los niveles 1-17: 44, 51, 59, 68, 91, 108, 126, 143, 160 (nivel 9), 243 (12) y 369 (17). Por encima del 17 se sigue usando la fórmula de vida de los jugadores.
- [ ] **Habilidades de los monstruos de la misión** (validar en el juego). Todas cada ~6 s con 872 como autoataque:
  - Little Ladybug: acción 370, potencia 220.
  - Wharf Rat: acción 373, potencia 200 (estimada: en la captura falló).
  - Lost Lamb: acción 591, potencia 160. Además pega más flojo que otros monstruos de su nivel (`damage_percent: 55` en su timeline).
  Otros monstruos vistos en una FATE (no están en los dropins todavía): base 22 (nivel 3) usa la acción 344 cada ~4 s (4-5 de daño) y lanza la 346 sobre sí mismo (2,2 s de lanzamiento); base 331 (nivel 7) lanza la 970 (0,7 s, 8 de daño mágico).
- [ ] **Validar críticos, fallos y paradas.** Críticos: 5 % y ×1,4 con las estadísticas base (sube con el crítico del equipo), para jugadores y monstruos. Los monstruos fallan el 12 % de sus golpes a jugadores y los jugadores paran el 10 % (−20 % de daño). Valores en `servers/world/src/server/action.rs` (`ENEMY_MISS_CHANCE`, `PLAYER_PARRY_CHANCE`), aproximados con las capturas. Pendiente: golpes directos y que la evasión/parada dependan de las estadísticas.
- [ ] **Recast.** El servidor ahora avisa en el log si una acción llega antes de que termine su recast (Heavy Swing y Maim: 2,5 s, igual que en la captura de retail). Solo avisa; no la rechaza.
- [ ] **IA de los monstruos.** Deambulan cada 10 s (`MOB_WANDER_TIME`) y dejan de perseguir si no encuentran camino en la navmesh. Mejorar: frecuencia de deambular, no perder el objetivo, y ajustar las posiciones de los dropins (vienen de Sapphire 3.x) a la navmesh.
- [ ] **Alcance del autoataque con el tamaño real del monstruo.** Ahora se usa 4 yalms fijos para cuerpo a cuerpo; retail usa 3 yalms desde el borde de su cuerpo.

## Spawn y despawn de monstruos

- [ ] **Validar el despawn y el respawn.** Kawari ya los tiene: al morir, el monstruo se desvanece a los 8 s (`DEAD_FADE_OUT_TIME`), desaparece 2 s después (`DEAD_DESPAWN_TIME`) y reaparece a los 2 min (`MOB_RESPAWN_TIME`), solo en zonas de campo (`should_respawn_mobs`). Comprobar en el juego que funciona con los dropins.
- [ ] **Usar los datos de Sapphire para controlar los spawns.** Cada monstruo de Sapphire trae `popInfo`: `popInterval` (segundos hasta reaparecer), `popRate`, `nonpop` y `repopId`. Sapphire solo usa `popInterval` (`Territory::updateSpawnPoints`) y no limita la población. Pasar estos campos al conversor de dropins y usarlos en Kawari en lugar de los 2 min fijos.
- [ ] **Revisar la cantidad de monstruos.** Middle La Noscea tiene 102 puntos de spawn solo de los tres monstruos de la misión, y Lower La Noscea 86. Comprobar si hay puntos duplicados o alternativos que en retail no están activos a la vez (`popRate`, `repopId`).
- [ ] **Control dinámico de población** (diseño propio, Sapphire no lo tiene). Valores iniciales, todos configurables en `config.yaml`:
  - **Grupos de spawn** por área de caza, usando las capas de los dropins. Cada grupo tiene su propio medidor de población.
  - **Población base** sin jugadores cerca: 40 % de los puntos del grupo activos.
  - **Escala por jugadores interactuando** (cerca del grupo y con alguna muerte ahí en los últimos 5 min): +15 % por jugador, hasta el 100 %.
  - **Respawn acelerado por muertes recientes**: el tiempo base (`popInterval` de Sapphire o 2 min) se reduce con las muertes del grupo en los últimos minutos, hasta un mínimo del 25 %.
  - **No aparecer encima de un jugador**: elegir un punto libre al azar a más de 20 yalms de cualquier jugador.

## `avance/v0.4.0`

- [ ] **Experiencia al matar.** Basada en `ExpToNext` del nivel del monstruo (la columna `BaseExp` que usa Sapphire ya no existe en 7.x), ajustada por diferencia de nivel, con bonificación por cadena. Valores configurables en `config.yaml`: `exp_kills_per_level` (15), `chain_window_seconds` (30), `chain_bonus_per_step` (10 %), `chain_max_bonus` (100 %).
- [ ] **Loot.** Copiar las 310 tablas de `data/lootTables/bnpc` de Sapphire, enlazarlas por el nombre en inglés del monstruo (Wharf Rat → `bnpc_wharfRat`) y añadir los objetos al inventario al morir. Los objetos de misión los da cada script de misión, no estas tablas.
- [ ] **Pregenerar navmesh.** Modo de `kawari-navimesh` que recorra las zonas del cliente (por defecto campo y ciudades, opción para todas), se salte las que ya existan y las guarde en `navimesh_path`.

## Otros

- [ ] Los scripts con enlaces simbólicos (`EnemyAutoAttack_00870.lua` y `WarpInn*.lua`) fallan en Windows sin `core.symlinks`. Valorar cambiarlos por copias.
- [ ] La conexión de chat (`client_chat_loop` en `servers/world/src/main.rs`) y la del lobby siguen leyendo un paquete por lectura del socket. Aplicarles el mismo búfer con `take_packet` que ya usa la conexión de juego.
