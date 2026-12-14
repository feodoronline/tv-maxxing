# TV_MAXXING

[English](https://github.com/feodoronline/tv-maxxing/blob/main/README.md) · **Español** · [Русский](https://github.com/feodoronline/tv-maxxing/blob/main/README.ru.md)

Herramientas de código abierto para dejar un televisor Sony BRAVIA con Android TV limpio,
rápido y con buen aspecto (en desarrollo, ver [PLAN.md](https://github.com/feodoronline/tv-maxxing/blob/main/PLAN.md)):

- **`bravia-maxx`**: programa de línea de comandos que encuentra la TV, desactiva de forma
  reversible rastreo, anuncios y apps inútiles, y lo deshace todo si hace falta. En inglés,
  español y ruso.
- **Maxx Launcher** (prevista para la v0.2): pantalla de inicio clara y tranquila para la TV, con tema oscuro, búsqueda por voz y muchos ajustes.
- **Skill para asistentes de IA** (prevista para la v0.3): instrucciones para que una IA te guíe en el proceso.

> TV_MAXXING no tiene relación con Sony. "BRAVIA" se usa solo para indicar con qué televisores funciona.

## Funciona con cualquier IA, o sin ninguna

- `bravia-maxx` es un programa normal: **no necesita ninguna IA**.
- Su salida `--json` es igual en todos los idiomas, así que cualquier asistente o script puede leerla.
- La skill, prevista para la v0.3, será Markdown en el formato abierto `SKILL.md`: podrán seguirla
  Claude, Codex, Gemini, Cursor o cualquier otro asistente, o podrás pegarla en un chat.
- Para trabajar en este repositorio con un agente de programación, sus reglas están en [AGENTS.md](https://github.com/feodoronline/tv-maxxing/blob/main/AGENTS.md).

## Instalar

macOS y Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.ps1 | iex"
```

O descarga el archivo de tu sistema en [Releases](https://github.com/feodoronline/tv-maxxing/releases), o compílalo con
[Rust](https://rustup.rs): `cargo install --locked --git https://github.com/feodoronline/tv-maxxing bravia-maxx`.
Cada archivo con el programa lleva su suma SHA-256 y una atestación de GitHub, para comprobar que se compiló aquí:
`gh attestation verify <archivo> --repo feodoronline/tv-maxxing`.

## Limpiar una BRAVIA

1. En la TV: Ajustes → Preferencias del dispositivo → Información (o Acerca de) → pulsa 7 veces
   en *Compilación*.
2. Vuelve a Preferencias del dispositivo → Opciones para desarrolladores → activa *Depuración USB*.
3. En el ordenador:

```bash
bravia-maxx scan        # busca la TV; idioma del sistema (--lang en, es, ru)
bravia-maxx doctor      # informe de la TV; no cambia nada
bravia-maxx debloat     # qué desactivaría y por qué, y luego pregunta
bravia-maxx perf        # animaciones a 0,5x, para que los menús vayan más rápidos (pregunta antes)
bravia-maxx restore     # deshace el último cambio; --all los deshace todos
```

- `bravia-maxx` se conecta por ADB por su cuenta: no hace falta instalar `adb`. La primera vez te
  pide confirmar la TV, y la TV pide permiso para este ordenador; marca "Permitir siempre desde
  este ordenador".
- Antes de cambiar nada enseña la lista completa y pregunta, y guarda una copia de seguridad en
  `~/.config/bravia-maxx/backups/` (en Windows, `%APPDATA%\bravia-maxx\backups\`). Las apps se desactivan, nunca se desinstalan. Con `--dry-run`
  solo enseña lo que haría.
- `apps` lista las apps del perfil y su estado; `perf --measure` mide cuánto consume la pantalla de
  inicio en reposo.
- El launcher de Google solo se desactiva con `--include-caution`, y solo mientras otro launcher
  (como Projectivy) sea la pantalla de inicio.
