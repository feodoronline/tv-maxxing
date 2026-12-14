# Plan: launcher propio para Android TV

Un launcher (pantalla de inicio) para Android TV con estética tipo Apple TV, escrito en Kotlin
con vistas clásicas de Android (sin Compose), pensado para televisores con poca memoria.
Primera TV objetivo: Sony BRAVIA KD-65AG8 (Android TV 9, API 28, 2 GB de RAM, 4K a 1080p de UI).

Nombre provisional: **Maxx** (paquete `dev.tvmaxxing.launcher`). Se puede cambiar.

## Objetivos

| Objetivo | Medida | Cómo se comprueba |
|---|---|---|
| No gastar nada en reposo | 0 fotogramas/s sin pulsar el mando | `dumpsys gfxinfo` durante 10 s |
| Poca memoria | < 40 MB PSS en la pantalla de inicio | `dumpsys meminfo` |
| Arranque inmediato | < 400 ms en frío al pulsar Home | `am start -W` |
| App ligera | APK < 1 MB | tamaño del APK de release |
| Privacidad | Sin permiso de Internet, sin ID de publicidad, sin analíticas | `dumpsys package` |
| Funciona sin Google | Solo APIs del sistema Android | — |

Referencia actual: Projectivy dibuja ~55 fps en reposo, ~40 % de un núcleo y ~80 MB.

## Estructura del repositorio

```
TV_MAXXING/
├── README.md                 Presentación del proyecto, capturas, cómo instalar
├── PLAN.md                   Este documento
├── docs/
│   ├── design.md             Especificación visual (medidas, colores, animaciones)
│   ├── performance.md        Mediciones antes/después en la TV real
│   └── screenshots/
├── launcher/                 Proyecto Android (Gradle)
│   ├── settings.gradle.kts
│   ├── build.gradle.kts
│   ├── gradle/libs.versions.toml
│   └── app/src/main/
│       ├── AndroidManifest.xml
│       ├── kotlin/dev/tvmaxxing/launcher/
│       │   ├── MainActivity.kt
│       │   ├── data/
│       │   │   ├── AppEntry.kt          Modelo: paquete, nombre, banner, color dominante
│       │   │   ├── AppRepository.kt     Lista de apps + cambios (instalar/desinstalar)
│       │   │   └── LayoutStore.kt       Orden y apps ocultas (archivo local)
│       │   ├── art/
│       │   │   ├── ArtworkLoader.kt     Banners/iconos escalados al tamaño exacto, en caché
│       │   │   └── Backdrop.kt          Fondo difuminado precalculado por app
│       │   └── ui/
│       │       ├── HomeView.kt          Vista única que dibuja toda la pantalla
│       │       ├── Shelf.kt             Fila de apps: posiciones, foco, desplazamiento
│       │       ├── FocusAnimator.kt     Muelle de escala/brillo; se para al terminar
│       │       ├── Clock.kt             Reloj, se actualiza una vez por minuto
│       │       └── EditMode.kt          Reordenar y ocultar apps
│       └── res/                         Icono, fuente, colores, cadenas
└── tools/
    ├── bravia/               debloat.sh, restore.sh, disabled-packages.txt
    └── dev/
        ├── deploy.sh         Compila, instala en la TV y lo pone como inicio
        ├── screenshot.sh     Captura la pantalla de la TV o del emulador
        └── perf.sh           Mide fps en reposo, memoria y arranque
```

Un solo módulo Gradle (`:app`): el proyecto es pequeño y así compila más rápido.

## Arquitectura

**`MainActivity`** declara las categorías `HOME` y `LEANBACK_LAUNCHER`, modo `singleTask`, y no se
recrea al cambiar de configuración. Contiene una sola vista: `HomeView`.

**`HomeView`** dibuja todo con `Canvas` y aceleración por GPU, sin jerarquía de vistas:
- Solo pide un nuevo fotograma mientras hay una animación en curso. En reposo no dibuja nada.
- Gestiona el mando: izquierda/derecha mueve el foco, OK abre la app, mantener OK entra en modo edición.

**`AppRepository`** usa `PackageManager` para listar las apps con `LEANBACK_LAUNCHER` (y las de
`LAUNCHER` que no tengan versión TV), y `LauncherApps.Callback` para enterarse de instalaciones y
desinstalaciones sin hacer sondeos.

**`ArtworkLoader`** carga el banner de cada app (o crea uno a partir del icono si no tiene),
lo escala una vez al tamaño exacto de la tarjeta y lo guarda en una caché en memoria.
**`Backdrop`** genera el fondo difuminado de cada app en un hilo aparte (reducir a 1/8 y
difuminar) y lo guarda en disco, de modo que solo se calcula una vez.

**`LayoutStore`** guarda el orden y las apps ocultas en un archivo local pequeño. Sin base de datos.

Sin librerías externas salvo `androidx.core` y `androidx.profileinstaller` (para que la app
se compile a código nativo al instalarla).

## Diseño (detalle en `docs/design.md`)

Pantalla de 960×540 dp (1920×1080 px):
- **Mitad superior:** fondo grande de la app seleccionada, difuminado y con degradado oscuro hacia
  abajo. Al cambiar de app se funde en 250 ms y se para.
- **Fila de apps:** tarjetas 16:9 de 176×99 dp con esquinas de 12 dp, cinco visibles.
  La seleccionada crece un 10 %, gana sombra y un brillo diagonal que sigue la dirección del movimiento.
- **Arriba a la derecha:** reloj en fuente fina. Nada más en pantalla.
- **Colores:** fondo casi negro (#0B0B0F), texto blanco al 90 %, sin acentos chillones.
- **Fuente:** Inter (licencia OFL) incluida en el APK; si añade demasiado peso, la del sistema.

## Vista previa en local

1. **Emulador Android TV en el Mac:** imagen `android-tv` arm64, 1080p. Sirve para el día a día:
   `./gradlew installDebug` y se ve al momento.
2. **La BRAVIA real por ADB:** `tools/dev/deploy.sh` instala y pone el launcher como inicio.
   Las capturas se sacan con `adb exec-out screencap -p` y se ven en el Mac.

Las medidas de rendimiento se toman siempre en la TV real; el emulador no es representativo.

## Seguridad: cómo volver atrás

- Si el launcher falla, Android abre el inicio de emergencia de Sony.
- `adb shell pm enable com.google.android.tvlauncher` restaura el inicio de Google.
- Projectivy sigue instalado como alternativa.

## Fases

| Fase | Resultado | Commit |
|---|---|---|
| M0 | Proyecto Gradle que compila; pantalla negra que se registra como inicio en el emulador | `feat: esqueleto del launcher` |
| M1 | Lista real de apps, foco con el mando, abrir apps | `feat: fila de apps` |
| M2 | Diseño: fondo difuminado, tarjetas redondeadas, animación de foco, reloj | `feat: diseño estilo TV premium` |
| M3 | Modo edición: reordenar y ocultar, guardado | `feat: modo edición` |
| M4 | Medición en la BRAVIA y ajustes hasta cumplir los objetivos | `perf: …` + `docs/performance.md` |
| M5 | Instalación en la BRAVIA como inicio por defecto, README con capturas | `docs: README` |

## Git

- Rama `main` siempre compilable; cada fase en su rama (`m1-app-shelf`, …) y se fusiona al terminar.
- Commits pequeños con prefijos `feat:`, `fix:`, `perf:`, `docs:`, `chore:`.
- No se suben IPs, claves de firma ni `local.properties`.

## Decisiones pendientes

- Nombre definitivo del launcher.
- Licencia del repositorio (propuesta: MIT).
- ¿Repo público en GitHub más adelante?
