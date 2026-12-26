# Versionado de avances

Las ramas de avance de este fork usan versionado semántico (`vMAYOR.MENOR.PARCHE`).
La versión sube según el impacto del cambio, no según la fecha.

## Reglas

| Parte | Cuándo sube | Ejemplo |
|---|---|---|
| **MAYOR** | Cambios fuertes al código original: refactors grandes, cambios en la base de datos o en el protocolo, cambios que rompen compatibilidad | `v1.0.0` → `v2.0.0` |
| **MENOR** | Avances nuevos que no rompen nada: misiones, sistemas o scripts nuevos | `v1.2.0` → `v1.3.0` |
| **PARCHE** | Correcciones y ajustes pequeños: bugs, typos, valores en `constants.yml` | `v1.3.0` → `v1.3.1` |

Al subir una parte, las que están a su derecha vuelven a 0 (por ejemplo, `v1.3.2` → `v1.4.0`).

## Nombre de las ramas

```
avance/vX.Y.Z
```

Ejemplos: `avance/v0.2.0`, `avance/v0.2.1`, `avance/v1.0.0`.

## Etapa actual

- Mientras el fork esté en desarrollo se usa `0.x.y`.
- `v1.0.0` se reserva para cuando haya una base estable.
- La rama `avance-local/v2026.11.30` se considera **`v0.1.0`**, el punto de partida.
- Traer los cambios del proyecto original cuando cambia la versión del juego sube la versión **MENOR** (por ejemplo `avance/v0.3.0`, que trae el soporte de 2026.11.25).

## Relación con otras versiones

- Este versionado es independiente de la versión del crate en `Cargo.toml` (`7.58.0`),
  que sigue siendo la del proyecto original.
- También es independiente de las etiquetas con fecha del proyecto original
  (por ejemplo `2026.10.16.0000.0000`).
