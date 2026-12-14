# TV_MAXXING

[English](README.md) · **Español** · [Русский](README.ru.md)

Herramientas de código abierto para dejar un televisor Sony BRAVIA con Android TV limpio,
rápido y con buen aspecto (en desarrollo, ver [PLAN.md](PLAN.md)):

- **`bravia-maxx`**: programa de línea de comandos que encuentra la TV, desactiva de forma
  reversible rastreo, anuncios y apps inútiles, y lo deshace todo si hace falta. En inglés,
  español y ruso.
- **Maxx Launcher**: pantalla de inicio ligera con estética tipo Apple TV.
- **Skill para asistentes de IA** (prevista para la v0.3): instrucciones para que una IA te guíe en el proceso.

> TV_MAXXING no tiene relación con Sony. "BRAVIA" se usa solo para indicar con qué televisores funciona.

## Funciona con cualquier IA, o sin ninguna

- `bravia-maxx` es un programa normal: **no necesita ninguna IA**.
- Su salida `--json` es igual en todos los idiomas, así que cualquier asistente o script puede leerla.
- La skill, prevista para la v0.3, será Markdown en el formato abierto `SKILL.md`: podrán seguirla
  Claude, Codex, Gemini, Cursor o cualquier otro asistente, o podrás pegarla en un chat.
- Para trabajar en este repositorio con un agente de programación, sus reglas están en [AGENTS.md](AGENTS.md).

## Limpiar una BRAVIA

1. En la TV: Ajustes → Preferencias del dispositivo → Información (o Acerca de) → pulsa 7 veces
   en *Compilación*.
2. Vuelve a Preferencias del dispositivo → Opciones para desarrolladores → activa *Depuración USB*.
3. En el ordenador, con [Rust](https://rustup.rs) instalado (con la v0.1 habrá descargas listas para usar):

```bash
cd cli
cargo run --release -- scan        # busca la TV; idioma del sistema (--lang en, es, ru)
cargo run --release -- doctor      # informe de la TV; no cambia nada
cargo run --release -- debloat     # qué desactivaría y por qué, y luego pregunta
cargo run --release -- perf        # animaciones a 0,5x, para que los menús vayan más rápidos (pregunta antes)
cargo run --release -- restore     # deshace el último cambio; --all los deshace todos
```

- `bravia-maxx` se conecta por ADB por su cuenta: no hace falta instalar `adb`. La primera vez te
  pide confirmar la TV, y la TV pide permiso para este ordenador; marca "Permitir siempre desde
  este ordenador".
- Antes de cambiar nada enseña la lista completa y pregunta, y guarda una copia de seguridad en
  `~/.config/bravia-maxx/backups/`. Las apps se desactivan, nunca se desinstalan. Con `--dry-run`
  solo enseña lo que haría.
- `apps` lista las apps del perfil y su estado; `perf --measure` mide cuánto consume la pantalla de
  inicio en reposo.
- El launcher de Google solo se desactiva con `--include-caution`, y solo mientras otro launcher
  (como Projectivy) sea la pantalla de inicio.
