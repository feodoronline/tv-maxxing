# Plan: TV_MAXXING

Herramienta pública y de código abierto para dejar un televisor **Sony BRAVIA con Android TV**
limpio, rápido y con buen aspecto. Tres piezas:

| Pieza | Qué es | Para quién |
|---|---|---|
| **`bravia-maxx`** (Rust) | Programa de línea de comandos: encuentra la TV, la analiza, desactiva rastreo y bloatware, instala el launcher y lo deshace todo | Cualquiera con una BRAVIA y un ordenador |
| **Maxx Launcher** (Kotlin) | Pantalla de inicio ligera, clara y tranquila (tema claro, oscuro o automático) | Cualquier Android TV |
| **Skill para agentes de IA** | Instrucciones en el formato abierto `SKILL.md` para que cualquier asistente (Claude, Codex, Gemini, Cursor…) guíe el proceso usando `bravia-maxx` | Quien quiera usar un asistente de IA (opcional) |

Principios comunes a las tres piezas:

- **Tres idiomas:** inglés, español y ruso (ver [Idiomas](#idiomas)).
- **Sin depender de ninguna IA:** `bravia-maxx` y el launcher funcionan solos. La skill es Markdown
  que entiende cualquier asistente, y las reglas para agentes de programación están en `AGENTS.md`,
  que leen Codex, Cursor y Copilot (`CLAUDE.md` lo importa; a Gemini CLI o Aider hay que indicárselo).
  El revisor de fases está en `docs/phase-review.md`, usable con cualquier IA.

TV de referencia para las pruebas: Sony BRAVIA KD-65AG8 (Android TV 9, API 28, 2 GB de RAM).

> TV_MAXXING no tiene relación con Sony. "BRAVIA" se usa solo para indicar con qué televisores funciona.

## Estructura del repositorio

```
TV_MAXXING/
├── README.md                  Qué es, capturas, instalación en 3 pasos (inglés)
├── README.es.md / README.ru.md  Lo mismo en español y en ruso
├── AGENTS.md                  Reglas para cualquier agente de IA que trabaje en el repo
├── CLAUDE.md                  Importa AGENTS.md (Claude Code)
├── PLAN.md                    Este documento
├── LICENSE                    MIT
├── Cargo.toml                 Espacio de trabajo de Rust (miembro: cli/) y perfil de compilación
├── dist-workspace.toml        Configuración de cargo-dist (sistemas, instaladores, acciones fijadas)
├── cli/                       bravia-maxx (Rust)
│   ├── Cargo.toml
│   ├── profiles/              Base de datos de apps por modelo (TOML, la amplía la comunidad)
│   │   ├── common.toml        Apps seguras de desactivar en todas las BRAVIA con Android TV
│   │   └── models/
│   │       └── atv3-4k.toml   Familia AG8/AF8/XG9x (Android TV 9), probado en KD-65AG8
│   └── src/
│       ├── main.rs            Comandos y opciones (clap)
│       ├── i18n.rs            Todos los textos que ve el usuario, en inglés, español y ruso
│       ├── discovery.rs       Busca TVs en la red (mDNS + API REST de Sony)
│       ├── adb.rs             Conexión ADB nativa (adb_client) y clave RSA; `--system-adb` como alternativa
│       ├── device.rs          Modelo, firmware, RAM, apps instaladas y su estado
│       ├── profile.rs         Carga los perfiles y elige el del modelo conectado
│       ├── backup.rs          Copia del estado antes de cada cambio
│       ├── report.rs          Informe de `doctor`
│       ├── target.rs          Elige la TV: por nombre, por IP o la única BRAVIA de la red
│       ├── known.rs           TVs ya conectadas (confirmación la primera vez)
│       └── actions/
│           ├── debloat.rs     Desactivar/reactivar apps según el perfil
│           ├── perf.rs        Animaciones, procesos en segundo plano, medición de fps y memoria
│           ├── launcher.rs    Instalar el launcher y ponerlo como inicio
│           └── restore.rs     Volver al estado guardado
├── launcher/                  Maxx Launcher (Android, Gradle, Kotlin sin Compose)
│   └── app/src/main/kotlin/dev/tvmaxxing/launcher/
│       ├── MainActivity.kt
│       ├── data/              AppRepository, LayoutStore
│       ├── art/               ArtworkLoader, Background (foto, cristal, resplandor)
│       └── ui/                HomeView, Shelf, FocusAnimator, Clock, EditMode
├── skill/
│   └── bravia-maxx/SKILL.md   Skill para cualquier agente de IA
├── docs/
│   ├── phase-review.md        Instrucciones del revisor de cada fase (cualquier IA)
│   ├── profiles.md            Cómo crear o corregir un perfil para tu modelo
│   ├── design-brief.md        Brief del launcher: usuarios, alcance, referencias (L0)
│   ├── design.md              Especificación visual del launcher (L1)
│   ├── performance.md         Mediciones antes/después en TVs reales
│   └── screenshots/
├── tools/dev/                 Scripts de desarrollo del launcher (deploy, captura, medición)
└── .github/workflows/
    ├── ci.yml                 fmt, clippy y tests (incluida la validación de perfiles) en
    │                          Linux, macOS y Windows; desde v0.2, también el launcher
    └── release.yml            Generado por cargo-dist: al subir un tag vX.Y.Z, binarios para
                               macOS/Linux/Windows; desde v0.2, también el APK firmado
```

Los antiguos scripts de `tools/bravia/` se eliminaron al terminar C3: `bravia-maxx` hace lo mismo con más garantías.

## `bravia-maxx`: la herramienta de línea de comandos

### Comandos

```
bravia-maxx scan                  Lista las BRAVIA de la red (nombre, modelo, IP, ADB abierto o no)
bravia-maxx doctor [tv]           Modelo, Android y compilación, parche de seguridad, memoria,
                                  almacenamiento, pantalla de inicio, animaciones y número de apps.
                                  No cambia nada. Desde C2 añade el perfil y las apps de rastreo
                                  activas. El consumo en reposo se mide con `perf --measure`.
bravia-maxx apps [tv]             Las apps del perfil con su estado y motivo; --all, todas
bravia-maxx debloat [tv]          Muestra el plan, pide confirmación y lo aplica
       --dry-run                  Solo muestra el plan
       --only tracking,ads        Limita a algunas categorías
bravia-maxx perf [tv]             Animaciones a 0,5x (--animations 0|0.5|1)
       --measure                  Mide fotogramas, CPU y memoria de la pantalla de inicio en reposo
bravia-maxx launcher install [tv] Instala Maxx Launcher y lo pone como inicio
bravia-maxx restore [tv]          Vuelve al estado de antes del último debloat o perf
       --all                      Deshace todo lo que hizo bravia-maxx en esa TV
       --backup <archivo>         Una copia concreta (incluidas las que hace restore)
       --list                     Lista las copias de todas las TVs (sin conectarse)
```

Si solo hay una TV en la red, `[tv]` se puede omitir. Si no, se indica por IP o por nombre.

### Reglas de seguridad

- **Nunca desinstala:** solo `pm disable-user`, que se deshace con `pm enable`.
- **Copia antes de tocar nada:** guarda el estado de cada app y ajuste que se va a cambiar en
  `~/.config/bravia-maxx/backups/<serie de la TV>/<hora>-<acción>.json`. Si la copia no se puede
  guardar, no se cambia nada; se escribe con un nombre temporal, así que un disco lleno no deja una
  copia rota. `restore` vuelve a ese estado (una app reactivada queda "activada", que funciona igual
  que el estado por defecto de Android) y antes guarda el estado actual, así que también se puede
  deshacer. Las copias se validan al leerlas (nombres de paquete, ningún paquete protegido, ajustes
  de una lista fija, valores en rango) y solo se usan en la TV donde se hicieron: mismo número de
  serie o, si la TV no lo da, mismo producto. Una copia que no se puede leer o de otra TV se salta
  con un aviso. El nombre de la carpeta solo admite `[A-Za-z0-9-]`.
- **Nunca a partir de una suposición:** si la TV no devuelve los ajustes de animación (o la lista de
  apps), no se cambia nada ni se guarda una copia con valores supuestos.
- **Comprobación después de cambiar:** se vuelve a leer la TV y se informa de cualquier cambio que
  la TV aceptó pero no aplicó. Si algo falla, el código de salida es 1; si la conexión se corta a
  mitad, se avisa de que la TV puede haber quedado a medias, con la copia y cómo deshacerlo.
- **Solo cuatro tipos de cambio** (`changes.rs`): desactivar o activar una app, y poner o quitar
  uno de los tres ajustes de animación. No hay ningún camino que desinstale.
- **Confirmación siempre:** enseña la lista completa y espera un "sí" (o `--yes` en scripts). Con
  `--json` no se enseña la lista, así que hace falta `--yes`. Si se ha preguntado, se vuelve a leer
  la TV antes de cambiar nada y, si el plan ya no es el mismo, no se hace nada.
- **Modelos sin perfil probado:** solo se aplica `common.toml`, y se avisa.
- **Nunca deja la TV sin pantalla de inicio:** no desactiva la pantalla de inicio actual, ni un
  launcher conocido si no hay otro launcher funcionando. Vale también para `restore`.
- **Sin telemetría:** solo se conecta a la TV de la red local.

### Perfiles

Un archivo TOML por familia de modelos. Cada app lleva su motivo, para que el usuario sepa qué
está aceptando y la comunidad pueda revisarlo:

```toml
[match]
product = ["BRAVIA_ATV3_4K_EU"]
android = ["9"]
tested_on = ["KD-65AG8"]

[[app]]
package = "tv.samba.ssm"
category = "tracking"
risk = "safe"
reason.en = "Samba TV: recognises what is on screen (ACR) to target advertising."
reason.es = "Samba TV: reconoce lo que se ve en pantalla (ACR) para dirigir publicidad."
reason.ru = "Samba TV: распознаёт изображение на экране (ACR) для таргетированной рекламы."
```

Categorías: `tracking`, `ads`, `bloat`, `launcher`. Riesgo: `safe` (por defecto) o `caution`
(solo con `--include-caution`). El motivo lo lee el usuario antes de aceptar: inglés obligatorio,
español y ruso opcionales (si faltan, se muestra en inglés). Los perfiles van dentro del programa
(`include_str!`), y `--profile <archivo>` usa otro perfil de modelo para probarlo. Los tests
comprueban que los perfiles integrados son válidos y no repiten apps; la CI los ejecuta en Linux, macOS y Windows.
Guía para la comunidad: `docs/profiles.md`.

Reglas del plan de `debloat`: nunca se desactiva la app que es ahora la pantalla de inicio, y una
app `launcher` solo se desactiva si otro launcher (instalado por el usuario o conocido, no la
pantalla de reserva de Android) es la pantalla de inicio y está activo. El launcher de Google va
como `caution`. Hay una lista de paquetes que ningún perfil puede incluir (System UI, Ajustes,
servicios de Google Play, proveedores de contenido, asistente de configuración...), y los textos de
los perfiles no pueden llevar caracteres de control. `atv3-4k` solo se aplica al producto probado (`BRAVIA_ATV3_4K_EU`); otras
regiones se añadirán cuando alguien las pruebe.

### Detalles técnicos

- **ADB nativo** con la librería `adb_client`: el usuario no necesita instalar `adb` ni Java.
  Usa siempre una clave propia, generada una vez en `~/.config/bravia-maxx/` (permisos 600); la
  TV pide permiso solo la primera vez. No reutiliza la de `adb` (`~/.android/adbkey`) a propósito:
  el ADB por red de Android 9 no comprueba quién está al otro lado, así que un aparato de la red
  que se hiciera pasar por la TV podría reenviar nuestra firma a otro dispositivo; con una clave
  propia solo serviría en las TVs autorizadas para `bravia-maxx`. `--system-adb` usa el programa
  `adb` y, por tanto, su clave: no tiene esta protección.
- **Aviso de permiso:** si la TV no contesta en 2 s, se avisa al usuario de que mire la TV, y se
  espera hasta 60 s. La librería solo espera 10 s por intento, así que se reintenta; con el aviso
  abierto, los reintentos no crean avisos nuevos (comprobado en la KD-65AG8). Android 9 no
  comunica el "Cancelar": tras cancelar, el siguiente reintento vuelve a mostrar el aviso, y por
  eso el mensaje indica Ctrl+C para no permitirlo.
- **TVs conocidas:** la primera vez que un comando va a conectar con una TV encontrada en la red
  (no escrita por IP), pide confirmación, como SSH; después la recuerda, con el nombre que anuncia,
  en `~/.config/bravia-maxx/known_tvs.json`. Si esa dirección anuncia otro nombre, vuelve a
  preguntar. `--yes` se salta la pregunta. Solo se aceptan IPs IPv4 de la red local.
- **Varias direcciones de una TV:** se agrupan solo si coinciden el id de Chromecast, el nombre y el
  modelo, y si tienen la misma confianza. Una dirección nueva nunca se agrupa con una TV conocida:
  si alguien imita a la TV, aparecen dos y el usuario tiene que elegir.
- **Búsqueda:** mDNS (`_androidtvremote2._tcp`, `_googlecast._tcp`) y la API REST de Sony
  (`/sony/system`) para confirmar el modelo.
- **Distribución:** binarios en GitHub Releases generados con `cargo-dist` (macOS arm64/x86_64,
  Linux x86_64/arm64, Windows x86_64), cada uno compilado en su propia máquina de GitHub; cada
  archivo con el programa lleva suma SHA-256 y atestación de GitHub (`gh attestation verify`). Instaladores de una línea para
  macOS/Linux (`sh`) y Windows (PowerShell), que instalan en `~/.local/bin`; también
  `cargo install --git` y, si se publica en crates.io, `cargo install bravia-maxx`. Más adelante,
  Homebrew. Los binarios de macOS no están firmados por Apple: el instalador no los marca como
  descargados, pero un archivo bajado con el navegador puede necesitar
  `xattr -d com.apple.quarantine bravia-maxx`.
- **Sin TLS propio:** solo se habla HTTP con la TV (API REST de Sony) y ADB, así que `ureq` va sin
  TLS. `adb_client` trae `rustls` con `ring` para el emparejamiento de Android 11+.

## Maxx Launcher

Launcher para Android TV (nombre decidido: Maxx Launcher, paquete `dev.tvmaxxing.launcher`), claro y
tranquilo como las referencias del usuario, escrito en Kotlin con vistas clásicas de Android (sin
Compose) y una única vista que dibuja toda la pantalla.

### Objetivos

| Objetivo | Medida | Cómo se comprueba |
|---|---|---|
| No gastar nada en reposo | 0 fotogramas/s sin pulsar el mando | `dumpsys gfxinfo` durante 10 s |
| Poca memoria | < 40 MB PSS | `dumpsys meminfo` |
| Arranque inmediato | < 400 ms en frío al pulsar Home | `am start -W` |
| App ligera | APK < 2 MB (con tres fotos de fondo) | tamaño del APK de release |
| Privacidad | Sin permiso de Internet, sin ID de publicidad, sin analíticas | `dumpsys package` |

Referencia actual: Projectivy dibuja ~55 fps en reposo, usa ~40 % de un núcleo y ~80 MB.

### Arquitectura

- **`MainActivity`**: categorías `HOME` y `LEANBACK_LAUNCHER`, `singleTask`, sin recrearse al cambiar la configuración.
- **`HomeView`**: dibuja todo con `Canvas` y GPU; solo pide fotogramas mientras hay una animación.
- **`AppRepository`**: apps con `LEANBACK_LAUNCHER` (y `LAUNCHER` sin versión TV) vía `PackageManager`;
  cambios de instalación con `LauncherApps.Callback`, sin sondeos.
- **`ArtworkLoader`**: banners escalados una vez al tamaño exacto y color principal de cada app,
  calculados una sola vez en otro hilo y guardados en memoria.
- **`Background`**: el fondo elegido en ajustes; por defecto, una foto (una para el tema claro y
  otra para el oscuro). Su versión difuminada para el cristal esmerilado se calcula al cargarla,
  en un hilo propio, sobre una copia de 1/8 (unos milisegundos). El resplandor del color de la
  app es una opción.
- **`LayoutStore`**: orden y apps ocultas en un archivo pequeño.
- Sin dependencias (solo la plataforma). Accesibilidad: de momento la vista describe el elemento
  enfocado y avisa a TalkBack en cada movimiento; un árbol de nodos virtuales queda para L5. En
  Android 8.0/8.1 (API 26–27) las sombras de paneles y tarjetas no se dibujan (`setShadowLayer`
  sobre formas solo funciona con aceleración por hardware desde API 28); es solo estético.

### Diseño

El brief (`docs/design-brief.md`, L0) manda: usuarios, alcance, referencias y decisiones (tema
automático por defecto, foto de fondo con paneles de cristal esmerilado, búsqueda por voz, ajustes con
mucha personalización). La especificación visual se escribe en L1 en `docs/design.md`, con
maquetas aprobadas por el usuario; no se programa nada visual antes.

Lo que se sabe de la TV de referencia (KD-65AG8, leído por ADB el 14-12-2026):
- Pantalla 1920×1080 a densidad 320: el lienzo es de **960×540 dp**; un banner de 320×180 px
  mide 160×90 dp.
- **Unas 30 apps de TV** instaladas, la mitad de vídeo y el resto utilidades de Sony y del
  sistema. Una sola fila no basta: hace falta distinguir favoritas y "todas las apps".
- **Inspiración, no copia:** se toma la sensación de las referencias (calma, profundidad, foco
  claro), sin recursos, iconos ni fuentes de otros productos (SF Pro solo se puede usar en
  plataformas de Apple).

### Vista previa

1. **Emulador de Android TV en el Mac** (imagen `android-tv` arm64, 1080p) para el día a día.
2. **La BRAVIA real por ADB** para medir rendimiento: `tools/dev/deploy.sh` instala, pone el
   launcher como inicio y saca capturas con `adb exec-out screencap -p`.

## Idiomas

Inglés, español y ruso en todo lo que ve el usuario:

- **`bravia-maxx`:** mensajes y ayuda en `cli/src/i18n.rs`; si falta una traducción, no compila.
  El idioma se elige con `--lang en|es|ru`, la variable `BRAVIA_MAXX_LANG` o el idioma del
  sistema (si el primero no está disponible, el siguiente de la lista del sistema), y si no es
  ninguno de los tres, inglés. `LC_ALL=C` fuerza el inglés. La salida `--json` no se traduce.
  Los errores de opciones mal escritas (los genera la librería clap) salen en inglés, y las causas
  técnicas de un error (del sistema o de librerías) se muestran como "detalle técnico" bajo un
  mensaje traducido.
- **Launcher:** recursos de Android en `values/`, `values-es/` y `values-ru/`; sigue el idioma de la
  TV por defecto y se puede fijar otro en sus ajustes.
- **README:** `README.md` (inglés), `README.es.md`, `README.ru.md`.
- **Skill:** el asistente responde en el idioma del usuario; la skill no necesita traducirse.
- `PLAN.md` y los commits siguen en español; `docs/` en inglés.

## Skill para agentes de IA

`skill/bravia-maxx/SKILL.md` usa el formato abierto `SKILL.md` y no menciona herramientas de
ningún proveedor: sirve con Claude, Codex, Gemini, Cursor o cualquier asistente que pueda
ejecutar comandos, y también se puede pegar en un chat. Enseña al asistente a:
1. Ejecutar `bravia-maxx scan` y `doctor`, y explicar el resultado en lenguaje claro.
2. Proponer qué desactivar agrupado por categorías y esperar la confirmación del usuario.
3. Aplicar los cambios con `bravia-maxx` (nunca con comandos `adb` sueltos) y comprobar el resultado.
4. Ayudar a crear un perfil nuevo cuando el modelo no tiene uno, para enviarlo como PR.

## Fases y versiones

| Versión | Contenido |
|---|---|
| **v0.1** | `bravia-maxx`: `scan`, `doctor`, `apps`, `debloat`, `perf`, `restore` + perfiles `common` y `atv3-4k` + binarios en Releases |
| **v0.2** | Maxx Launcher: favoritas y todas las apps, temas claro/oscuro/automático, búsqueda por voz, ajustes, modo edición; `bravia-maxx launcher install` |
| **v0.3** | Skill para agentes de IA, `docs/profiles.md`, plantilla de PR para perfiles nuevos |
| **v1.0** | Perfiles de varias familias (Android TV 9/10 y Google TV) probados por la comunidad |

Orden de trabajo de v0.1:
1. **C0:** proyecto Rust, `scan` funcionando contra la red real.
   **C0b:** textos en inglés, español y ruso; `AGENTS.md` y README en tres idiomas.
2. **C1:** conexión ADB nativa y `doctor`. Una TV con cable y Wi-Fi sale una sola vez: se agrupan
   sus direcciones por el identificador que anuncia Chromecast (`id`), que no necesita ADB ni
   permiso de la TV. (Se descartó `ro.serialno` porque obliga a conectar por ADB a cada TV durante
   `scan`, y eso puede hacer saltar el aviso de permiso en todas.)
3. **C2:** formato de perfiles, `apps` y `debloat --dry-run`; `doctor` muestra el perfil y las apps
   de rastreo activas. En C2, `debloat` solo enseña el plan (con o sin `--dry-run`).
4. **C3:** copias de seguridad, `debloat` real, `perf` y `restore`, probados en la KD-65AG8.
   `perf` solo cambia las animaciones: los demás ajustes de rendimiento de las opciones de
   desarrollador (límite de procesos en segundo plano...) se pierden al reiniciar o pueden romper
   apps, así que no se tocan. Al terminar C3 se eliminaron los scripts de `tools/bravia/`.
5. **C4:** CI, `cargo-dist` y primera release. Los perfiles pasaron a `cli/profiles/`, dentro del
   crate, para que `cargo package` funcione (comprobado), y la raíz es un espacio de trabajo de
   Cargo. Hecho: repo público `feodoronline/tv-maxxing` y release v0.1.0 (14-12-2026), con el
   instalador y la atestación comprobados. Las máquinas macOS ARM de GitHub a veces no tienen
   capacidad: si un trabajo se cancela en cola, se relanza con `gh run rerun <id> --failed`; si
   pasa a menudo, `aarch64-apple-darwin` se puede compilar en `macos-15-intel`
   (`[dist.github-custom-runners]`).

Orden de trabajo de v0.2 (Maxx Launcher). Cada fase en su rama, con revisión como en v0.1:
1. **L0 — Brief:** quién usa la TV y cómo (apps más usadas, TV en directo, HDMI, mando),
   referencias visuales del usuario, alcance (qué entra en v0.2 y qué no) y nombre definitivo.
   Resultado: `docs/design-brief.md`.
2. **L1 — Diseño:** `docs/design.md` (rejilla, medidas en dp, tipografía, color de los dos temas
   y horas del automático, fondos, foco y movimiento, estados, textos en/es/ru) y maquetas de
   inicio, todas las apps, ajustes y modo edición, en tema claro y oscuro, para aprobarlas antes
   de programar. Nada de código Android hasta aprobarlo.
3. **L2 — Esqueleto:** JDK y SDK de Android (las licencias las acepta el usuario), proyecto Gradle,
   `MainActivity` como pantalla de inicio, lista de apps navegable con el mando sin diseño,
   `tools/dev/deploy.sh`, emulador de Android TV, y primeras mediciones en la BRAVIA.
   Hecho (14-12-2026): OpenJDK 17 de Homebrew (el paquete Temurin pide contraseña de
   administrador), Android Gradle Plugin 9.5.3 con Kotlin integrado, Gradle 9.9.4 con suma de
   verificación, `compileSdk`/`targetSdk` 37, `minSdk` 26, sin dependencias. Emulador: Android TV
   12 arm64 (no hay imágenes arm64 de Android 9 para Mac con Apple Silicon); lo propio de Android
   9 se prueba en la BRAVIA. Medido en el emulador con `tools/dev/deploy.sh --release --measure`
   (versión final firmada con la clave de depuración local): APK de 28 KB sin firmar y 38 KB
   firmado, arranque en frío de ~100–120 ms, 0 fotogramas en 10 s de reposo, 20 MB de memoria.
   En la BRAVIA KD-65AG8 (Android 9, misma versión final), frente a Projectivy medido igual:

   | | Maxx (esqueleto) | Projectivy |
   |---|---|---|
   | Arranque en frío (5 veces) | 190–1016 ms, mediana ~540 | 1333–1543 ms |
   | Arranque en caliente (volver a Inicio) | ~230 ms | ~190 ms |
   | Fotogramas en 10 s de reposo | 0 | ~550 (≈55 fps) |
   | Memoria (PSS) | 28 MB | 57 MB |

   El arranque en frío depende sobre todo de lo que tarda Android 9 en crear un proceso en esta TV
   (el esqueleto apenas hace nada); el objetivo de < 400 ms se revisa en L5 con el diseño real.
   **Aprendido:** en Android 9, instalar una segunda app que puede ser pantalla de inicio borra la
   elegida y el botón Inicio pregunta cuál usar; `deploy.sh` vuelve a fijar la anterior, y
   `bravia-maxx launcher install` (L5) tendrá que hacer lo mismo o fijar Maxx.
   **Aprendido:** en Android TV el launcher de Google tiene prioridad 2 en el filtro HOME, así que
   el botón Inicio lo sigue eligiendo aunque otro launcher tenga el rol HOME (Android 10+) o sea
   el preferido (Android 9). `bravia-maxx launcher install` (L5) tendrá que desactivarlo, y la
   regla `needed_for_home` debe contar Maxx Launcher instalado y activo como launcher que funciona.
4. **L3 — Pantalla de inicio:** el diseño de L1 con `HomeView` (Canvas): favoritas, banners,
   foto de fondo y cristal esmerilado, foco y animaciones, reloj, temas claro/oscuro/automático, botón de búsqueda por
   voz, "todas las apps"; textos en tres idiomas.
   Hecho en el emulador (14-12-2026): fotos de Unsplash comprobadas como gratuitas (no Unsplash+)
   y exportadas a WebP (410 KB); Inter e Inter Tight recortadas a latín y cirílico (245 KB); APK
   final de 597 KB; arranque en ~90–100 ms, 0 fotogramas en reposo, 28–30 MB. El botón de
   Ajustes abre de momento los ajustes de la TV (el panel propio llega en L4). Las pistas "mantén
   pulsado OK para organizar" anuncian L4: `main` no se publica como versión hasta tenerlo.
   Probado en la BRAVIA (14-12-2026, versión final): en ruso, con los banners reales y las seis
   favoritas por defecto; la búsqueda por voz abre el asistente de Google. Arranque en frío
   ~110–280 ms, 0 fotogramas en reposo, memoria estable de 31 MB (con un pico de ~56 MB los
   primeros segundos, al decodificar la foto y los banners: a reducir en L5). Contraste de la
   pista medido en pantalla: en oscuro caía a ~2:1 sobre la nieve; con un velo ovalado detrás del
   título queda en ≥ 4,8:1 (oscuro) y ≥ 6:1 (claro).
5. **L4 — Ajustes y organizar:** pantalla de ajustes (tema, fondo, tarjetas, tamaño del texto,
   movimiento, reloj, idioma, acceso a los ajustes de la TV), modo edición (mover, quitar de
   favoritas, ocultar) y `LayoutStore`. Sin TV en directo ni entradas HDMI (fuera de v0.2).
6. **L5 — Rendimiento e instalación:** objetivos de la tabla medidos en la BRAVIA;
   `bravia-maxx launcher install` (instala el APK y lo pone como inicio, con copia y `restore`);
   APK firmado en la release (la clave de firma la guarda el usuario, nunca el repo); v0.2.0.

## Git

- `main` siempre compila. Cada fase en su rama y se fusiona al terminar.
- Commits con prefijos `feat:`, `fix:`, `perf:`, `docs:`, `chore:`; versiones con tags `vX.Y.Z`.
- Un tag `vX.Y.Z` publica la release aunque fallen los tests (`release.yml` no depende de `ci.yml`):
  solo se crea sobre un commit de `main` con la CI en verde en los tres sistemas.
- Nada de IPs, claves de firma, claves ADB ni `local.properties` en el repo.

## Decisiones pendientes

- Publicar en crates.io (irreversible: una versión publicada no se borra; necesita la cuenta del
  usuario).
