# TV_MAXXING

[English](README.md) · **Español** · [Русский](README.ru.md)

Herramientas de código abierto para dejar un televisor Sony BRAVIA con Android TV limpio,
rápido y con buen aspecto (en desarrollo, ver [PLAN.md](PLAN.md)):

- **`bravia-maxx`**: programa de línea de comandos que encuentra la TV, desactiva de forma
  reversible rastreo, anuncios y apps inútiles, y lo deshace todo si hace falta. En inglés,
  español y ruso.
- **Maxx Launcher**: pantalla de inicio ligera con estética tipo Apple TV.
- **Skill para asistentes de IA** (prevista para la v0.3): instrucciones para que una IA te guíe en el proceso.

Hasta que `bravia-maxx` esté terminado, los scripts de `tools/bravia/` hacen la limpieza básica.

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
3. En el ordenador, con `adb` instalado:

```bash
./tools/bravia/debloat.sh <ip-de-la-tv>
```

Acepta el aviso "Permitir depuración USB" en la TV. Para deshacerlo todo:

```bash
./tools/bravia/restore.sh <ip-de-la-tv>
```

> La lista incluye el launcher de Google. Instala antes otro launcher (por ejemplo, el de este
> repo o Projectivy) o quita esa línea de `disabled-packages.txt`.

## Encontrar tu TV

```bash
cd cli && cargo run --release -- scan            # idioma del sistema
cargo run --release -- scan --lang ru            # o elige: en, es, ru
cargo run --release -- doctor                    # informe de la TV; no cambia nada
cargo run --release -- apps                      # apps del perfil y su estado
cargo run --release -- debloat --dry-run         # qué se desactivaría y por qué
```

`doctor` se conecta por ADB por su cuenta: no hace falta instalar `adb`. La primera vez te pide
confirmar la TV, y la TV pide permiso para este ordenador; marca "Permitir siempre desde este ordenador".
