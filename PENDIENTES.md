# Pendientes

Lista de trabajo pendiente del fork. Cuando algo se termine, se quita de aquí y se menciona en el commit.

## Por validar en el juego (`avance/v0.3.0`)

- [ ] **Kawari actualizado a la versión 7.58h1 del juego (2026.11.25)** con los cambios del proyecto original. Comprobar que el cliente actualizado entra y carga la zona.
- [ ] Cambiar a Middle La Noscea mientras se genera su navmesh ya no tumba el servidor.
- [ ] El autoataque no golpea fuera de alcance ni de espaldas, y se apaga al morir el objetivo.
- [ ] **Los monstruos se quedan quietos y no se pueden usar habilidades** (el jugador sí se mueve), es decir, el bucle del servidor se detiene. Ya no es el bloqueo entre el tick y los mensajes (ahora corren en la misma tarea). Falta la línea `WATCHDOG` del vigilante detallado para saber en qué paso se queda.
- [ ] Ya no aparece `desynced with the client's Oodle state` en combate (búfer de paquetes en la conexión de juego).
- [ ] Quitar el vigilante temporal (`servers/world/src/server/watchdog.rs`) cuando se confirme lo anterior.

## Misiones

- [ ] **Siguiente misión del Marauder** (`ClsExc050_00313`, id 313) no tiene script. Wyrnzoen la ofrece, pero el servidor la ignora.

## Combate

- [ ] **Números de daño en pantalla.** El servidor envía `ActionEffect` con el daño y la vida baja, pero el cliente no muestra los números (ni del jugador ni del monstruo). Probablemente algún campo del paquete no coincide con el cliente 7.x. Hace falta una referencia (captura o estructura documentada) antes de cambiarlo.
- [ ] **Daño desproporcionado frente a retail.** Kawari calcula el daño como `potencia / 100 × fuerza` (`calc_physical_damage` en `servers/world/src/zone_connection/stats.rs`), igual para jugadores y monstruos: sin daño del arma, sin defensa ni nivel del objetivo, sin variación aleatoria. Los monstruos usan la misma fórmula de estadísticas que los jugadores.
  Datos de retail (captura en una FATE, Marauder nivel 3-4, STR 31, 200 HP):
  - Jugador: autoataque 9-11 (media 10,3), Heavy Swing 15-17 (crítico 22), Maim en combo 28-29 (sin combo 10). Unos **0,082 de daño por punto de potencia**; Kawari da 0,31 (casi 4 veces más).
  - Monstruos de la FATE: ~55 HP (mueren con 52-89 de daño). Autoataque (872) 2-6, habilidades 347 = 1-2 (aplica un estado), 976 = 4-6, 1006 = 16-17.
  - Monstruos de la FATE: nivel 2 y 51 HP (`base 1258`, `name 895`); otro de la zona: nivel 4 y 68 HP (`base 313`, `name 349`).
  - Arma: Weathered War Axe (daño físico 8, retraso 3,20). Estadísticas a nivel 4: STR 31 (base 27), poder de ataque 31, DET 24, TNC 62, defensa 38.
  - Con la fórmula de la comunidad (Allagan Studies) cuadra: unos 0,109 de daño por punto de potencia, con autoataque de potencia 90, Heavy Swing 150 y f(AP) ≈ 109 (modificador de poder de ataque de tanque ≈ 31 a estos niveles). Maim no tiene script en Kawari (no hace daño).
  Plan: implementar esa fórmula para jugadores (potencia, f(AP), f(DET), f(TNC), daño del arma, retraso para el autoataque, ±5 %) y una tabla de vida y daño de monstruos por nivel ajustada a las capturas.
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
