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

- [ ] **Fusión con Kawari original (12 de diciembre).** Upstream corrigió los opcodes de eventos: el 453 (respuesta con hasta 4 resultados) es un EventReturn, no un EventYield. Nuestras quests (108, 111, 311, 313, 462, 463, 663) ahora atienden esas respuestas en `onReturn` y en `onYield` (`ANSWER_SCENES` + `onAnswer`). Los warps usan `WarpBuilder` (se quitaron `change_territory` y `change_territory_pop_range`). Probar de nuevo: aceptar y completar quests, la intro de Limsa (108, 109) y Making a Name (111).
- [ ] **Fusión con Kawari original (24 de diciembre).** Trae apartments (comprar con el Apartment Caretaker, destruir, listas), friend teleport a estates, el menú de guest access y las appeal tags. La columna nueva `house.friend_teleportable` se agrega sola a bases de datos viejas. Probar: que el personaje cargue bien y, si se usa housing, comprar un apartment.

## Misiones

- [ ] **PRIORIDAD: cadena inicial de Limsa Lominsa hasta el aetheryte.** Implementada siguiendo la captura de retail (`kawari-capture-dump ... events`); falta validarla en el juego:
  - [ ] Al aceptar *Close to Home* (108) se pasa al territorio 181 (Limsa en su versión inicial), donde el evento de la zona inicial impide salir (escena 10).
  - [ ] *Making a Name* (111, de Niniya; `SubSea001_00111.lua`) es la que saca de ahí: el segundo NPC lleva a Lower Decks (129), luego hay que recoger las 6 Peculiar Herb (objeto clave) y volver a informar.
    - Objetos clave desde la hoja `EventItem` (ya llegan a *Key Items*). Barra de interacción al recoger: `player:event_action(14)` ("Interacting", de rodillas, 2 s) y `onEventActionFinished`, confirmado con misiones3.txt (al acabar se manda `start 0`). El attune usa la 19 ("Attuning", 5 s): aetheryte de *Close to Home* (anidado) y aethernet shards confirmados; el aetheryte grande hablado directamente no está capturado.
  - [ ] *Close to Home*: sintonizar el aetheryte de la plaza (escenas 2 y 3), hablar con el siguiente NPC (4 y 5), con Blauthota (6) y volver a informar (7).
  - [ ] Fragmentos del aethernet: la primera vez solo sintonizan (escena 3) y el menú sale desde la segunda vez.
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
- [ ] **Monstruos dormidos lejos de los jugadores** (validar en el juego). Un monstruo sin objetivo y a más de 100 yalms (`MOB_ACTIVE_RANGE`, la distancia de visión normal) de todos los jugadores no deambula, no busca caminos ni avanza su timeline. Los que están peleando o siguiendo a alguien siempre se actualizan. Si el servidor sigue lento, el log avisa con `Server tick took ... ms` o `npc_behavior took ... ms`.
- [ ] **Alcance del autoataque con el tamaño real del monstruo.** Ahora se usa 4 yalms fijos para cuerpo a cuerpo; retail usa 3 yalms desde el borde de su cuerpo.

## Spawn y despawn de monstruos

- [ ] **Validar el despawn y el respawn.** Kawari ya los tiene: al morir, el monstruo se desvanece a los 8 s (`DEAD_FADE_OUT_TIME`), desaparece 2 s después (`DEAD_DESPAWN_TIME`) y reaparece a los 2 min (`MOB_RESPAWN_TIME`), solo en zonas de campo (`should_respawn_mobs`). Comprobar en el juego que funciona con los dropins.
- [ ] **Usar los datos de Sapphire para controlar los spawns.** Cada monstruo de Sapphire trae `popInfo`: `popInterval` (segundos hasta reaparecer), `popRate`, `nonpop` y `repopId`. Sapphire solo usa `popInterval` (`Territory::updateSpawnPoints`) y no limita la población. Pasar estos campos al conversor de dropins y usarlos en Kawari en lugar de los 2 min fijos.
- [ ] **Revisar la cantidad de monstruos.** Todas las zonas de La Noscea tienen las capas `LVD_BNPC_*` de Sapphire, generadas con `tools/sapphire_bnpcs_to_dropin.py`: Middle (s1f1) 369 (antes 102), Lower (s1f2) 390 (antes 86), Eastern (s1f3) 235, Western (s1f4) 360, Upper (s1f5) 134 y Outer (s1f6) 170. Comprobar en el juego si hay puntos duplicados o alternativos que en retail no están activos a la vez (`popRate`, `repopId`), y el rendimiento del servidor con tantos monstruos.
- [ ] **Agresividad según el nivel.** `hostile` sale de `activeType` de Sapphire (1 = pasivo): 39 agresivos en s1f1, 47 en s1f2, 139 en s1f3, 224 en s1f4, 71 en s1f5 y 128 en s1f6. Kawari los hace atacar a cualquier jugador a menos de 15 yalms, sin mirar el nivel ni `SenseInfo` (vista/oído y rangos 14/10). En retail un monstruo agresivo ignora a jugadores de nivel bastante más alto.
- [ ] **Habilidades de los monstruos** (validar en el juego). Cada monstruo usa la timeline `resources/timelines/<Nombre>_<base_id>.json`; los que no tienen una usan `Default.json`, que solo autoataca. Las timelines ahora se repiten cada `duración` segundos (antes una acción en el segundo 6 salía cada 13 s). Sacadas de pelea1.txt con `tools/mob_actions.py`:
  - pugil: Screwdriver (909) cada 12 s. megalocrab: Bubble Shower (566) cada 11 s. aurelia: Numbing Tendrils (588) con Paralysis cada 7 s. wild dodo: Peck (570) cada 8 s y Fowl Stench (571) con Accuracy Down. lost lamb: Fleece Butt cada 8 s (antes 6).
  - Falta: la duración de Paralysis y Accuracy Down (puse 15 s), el daño y ritmo de Fireball (413) de puk hatchling (nunca llegó a lanzarlo), y los efectos reales de los estados. Los ataques en área (Bubble Shower, Fowl Stench, Screwdriver) solo golpean al objetivo.
  - Monstruos de FATE o de misión vistos: killer wespe (Sharp Sting 918, Final Sting 919), Yellowjacket (Overpower 720, Barbaric Surge 474), cane toad (Labored Leap 1006), y los de la batalla de la misión de Marauder (island megalocrab con Big Scissors 567, Solkwyb the Enlightened, Broenbhar Rocksplitter).
- [ ] **Monstruos de FATE y de misiones.** Las capas `FATE_*`, `QST_*`, `LVD_guard_01`, `LVD_kakashi_01` (muñecos de entrenamiento) y `Grand_Company_Leve` de Sapphire no se convierten.
- [ ] **Control dinámico de población** (diseño propio, Sapphire no lo tiene). Valores iniciales, todos configurables en `config.yaml`:
  - **Grupos de spawn** por área de caza, usando las capas de los dropins. Cada grupo tiene su propio medidor de población.
  - **Población base** sin jugadores cerca: 40 % de los puntos del grupo activos.
  - **Escala por jugadores interactuando** (cerca del grupo y con alguna muerte ahí en los últimos 5 min): +15 % por jugador, hasta el 100 %.
  - **Respawn acelerado por muertes recientes**: el tiempo base (`popInterval` de Sapphire o 2 min) se reduce con las muertes del grupo en los últimos minutos, hasta un mínimo del 25 %.
  - **No aparecer encima de un jugador**: elegir un punto libre al azar a más de 20 yalms de cualquier jugador.

## `avance/v0.4.0`

- [ ] **Experiencia al matar** (validar en el juego). Flujo del retail: 2 s después de morir, `Defeated` (cat. 6) desde el enemigo, hunting log (cat. 542/543 y su EXP), kill chain (cat. 12), mensaje de EXP (cat. 7, con el id del enemigo), total de EXP (cat. 43), botín y luego el progreso de misión. Base: 45 + 5 × nivel del enemigo (confirmado del nivel 1 al 15, ±1). Enemigos más de 2 niveles por debajo dan menos: 80 % (3 niveles), 68 % (4), 59 % (5), 48 % (6); de 7 a 9 se extrapola, y 10 o más dan 0 (full.txt). Bonus como retail, redondeando hacia arriba: descanso +50 % (antes Kawari duplicaba la EXP por un error de redondeo) y kill chain +20/25/30/40 % (cadena 1 a 4; ventana de 100 s que baja 20 s por cadena; solo enemigos de tu nivel o más). Falta:
  - Enemigos de nivel 16 o más (se escala desde el 15 con `ExpToNext`, sin confirmar).
  - Qué pasa después de la cadena 4, y los +1 %/+2 % de algunos kills con cadena 0.
- [ ] **Hunting log** (validar en el juego). Progreso en la tabla nueva `hunting_log` (migración `hunting_log`, que también se aplica a bases de datos existentes). Por kill: ACS 542 (entrada, objetivo, kills); al completarla, ACS 543 (entrada, kills necesarios) y la EXP de `MonsterNote.Reward`. Entradas = (MonsterNote de ClassJob + 1) × 10000 + rango × 10 + 1..10 (30001-30010 para el rango 1 de Marauder). Las muertes solo cuentan después de completar la quest "Way of the ..." de la clase (`hunting_log::unlock_quests`; la de Rogue no está verificada). Falta:
  - `HuntingLogCategory` (opcode 898) como retail: uno por hunting log (0 a 11) al conectar, y otro tras cada kill que cuenta, con contadores y flags (5 bits por entrada: objetivos completos y entrada completa). El paquete de 808 bytes (opcode 542) no es del hunting log: siempre llega vacío.
  - Qué manda el retail al completar un rango.
  - Los hunting logs de Grand Company.
- [ ] **Misiones de full.txt** (validar en el juego): quest de Marauder 313 (rocas con Heavy Swing → evento `ActionResult`, tipo 18), On to Summerford (462), Fool Me Once (663) y la aceptación de Dressed to Call (463). Falta:
  - La duty de la 313 (quest battle 25, territorio 262): por ahora se da por ganada.
  - El resto de Dressed to Call.
- [ ] **Aetheryte**: al sintonizar, barra de 5 s, ACS 509, Teleport (unlock 4) si es el primero, `QuestNotice` 0 [1] y fin, sin menú (como el retail en Summerford Farms).
- [ ] **Berserk y Rampart**: dan su estado (86 y 1191), pero sus efectos (crítico y golpe directo garantizados, -20 % de daño recibido) todavía no se aplican al daño.
- [ ] **Botín** (validar en el juego). Tablas de Sapphire en `resources/loot_tables/` (309), buscadas por el nombre en inglés del enemigo (`BNpcName`). Paquetes como el retail: ACS 42, `LootMessage` (opcode 773), `InventoryActionAck` y `UpdateInventorySlot`. Solo el 25 % de los kills tira su tabla (`enemy_loot_chance`): en killmobs.txt soltaron Animal Skin 3 de 12 enemigos de FATE, y ninguno de 6 normales, mientras que las tablas de Sapphire darían algo casi siempre. Falta:
  - Más capturas para ajustar la probabilidad por enemigo.
  - Objetos HQ (se dan como NQ).
  - Aviso de inventario lleno.
  - Botín para el grupo.
- [ ] **Pregenerar navmesh.** Modo de `kawari-navimesh` que recorra las zonas del cliente (por defecto campo y ciudades, opción para todas), se salte las que ya existan y las guarde en `navimesh_path`.

## Otros

- [ ] Los scripts con enlaces simbólicos (`EnemyAutoAttack_00870.lua` y `WarpInn*.lua`) fallan en Windows sin `core.symlinks`. Valorar cambiarlos por copias.
- [ ] La conexión de chat (`client_chat_loop` en `servers/world/src/main.rs`) y la del lobby siguen leyendo un paquete por lectura del socket. Aplicarles el mismo búfer con `take_packet` que ya usa la conexión de juego.
