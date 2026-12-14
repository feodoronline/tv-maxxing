# Maxx Launcher: visual specification (phase L1)

The source of truth for phases L3 and L4. It follows the brief (`docs/design-brief.md`) and the
mockups the user approved on 14-12-2026 (kept in a private design canvas; the screens are
described here in full). All sizes are in dp on a **960×540 dp** canvas (1920×1080 px at density
320); text sizes are in sp and follow the "text size" setting.

## 1. Direction

Calm, light and deep: a full-screen nature photo, frosted-glass panels on top of it, bold
geometric type, and one clear focus. Light theme by day, dark by night. Nothing moves while
nobody touches the remote.

## 2. Canvas and safe area

- Safe margins (TV overscan): **48 dp** left and right, **24 dp** top, **27 dp** bottom. Text and
  focusable items stay inside; backgrounds and glass panels may bleed to 32 dp from the edge.
- One screen at a time, no scrolling of the whole page: Home, All apps, and Settings (a panel
  over Home).

## 3. Colour and themes

Two themes. **Automatic** (the default) is light from **07:00 to 20:00** and dark the rest of the
time; the user can change both hours. The switch is applied when Home is next shown (or the TV
wakes), never while it sits idle. The sun/moon toggle in the top bar sets light or dark at once
and turns "automatic" off; Settings can turn it back on.

| Token | Light | Dark | Use |
|---|---|---|---|
| `ink` | `#15171A` | `#F5F6F8` | Main text, icons |
| `ink2` | `#15171A` at 70 % | `#F5F6F8` at 74 % | Secondary text, labels |
| `glass` | white at 40 % | `#16181E` at 42 % | Glass panel tint |
| `glassLine` | white at 70 % | white at 16 % | 1 dp panel border, dividers |
| `glassHighlight` | white at 85 % | white at 14 % | 1 dp inner line along the top edge |
| `glassShadow` | `#141E28` at 14 %, y 10, blur 30 | black at 30 %, y 10, blur 30 | Panel shadow |
| `solid` | `#FAFAFC` at 94 % | `#282A32` at 92 % | Menus that must stay readable over cards |
| `cta` / `ctaInk` | `#15171A` / white | `#F5F6F8` / `#15171A` | Primary button, focused row, focused nav item |
| `toggleBg` / `knob` | `#15171A` at 8 % / white | black at 25 % / white at 24 % | Theme toggle |
| `scrim` | white 55 % → 0 at 58 %, 100° | black 45 % → 0 at 60 %, 100° | Over the photo, behind the title |

Contrast: `ink` and `ink2` on glass over either photo reach at least 4.5:1; the scrim exists so
that the large title also does over the brightest part of the photo. Check on the TV in L3.

## 4. Backgrounds

Chosen in Settings → Background. **Photo** is the default.

| Option | Light theme | Dark theme |
|---|---|---|
| Photo: Mist & Peak (default) | Misty mountain ranges | Snowy peak against a night sky |
| Photo: Agave | Misty mountain ranges | Deep blue agave leaves |
| Glow | `#F2F1EE` + glow | `#111114` + glow |
| Plain colour | `#F2F1EE` | `#111114` |

- **Photos** fill the screen (centre crop). They ship in the APK as WebP at 1920×1080, about
  200 KB each. Credits in "About": Aleš Krivec (mist), Alessio Soggetti (peak), Donald Giannatti
  (agave), Unsplash License.
- **Glow:** a radial gradient in the focused app's main colour (ellipse 58 % × 70 % of the
  screen, centred at 72 % × 34 %), at 22 % opacity in light and 34 % in dark, fading out at 72 %
  of its radius. It crossfades in 250 ms when the focus moves. The colour is the banner's dominant
  colour, computed once per app and cached.

## 5. Glass

Frosted glass, never "liquid" refraction (it would need the GPU all the time).

- The background photo is blurred **once** (radius about 24 dp, done at 1/8 size), on a
  background thread, and cached on disk per photo and screen size.
- A glass panel draws, in order: its rounded-rect clip, the matching part of the blurred photo,
  the `glass` tint, a 1 dp `glassLine` border, a 1 dp `glassHighlight` line along the top inner
  edge, and the `glassShadow` under it. Nothing is recomputed while idle.
- With the Glow or Plain backgrounds, glass is the tint, border and shadow only.

## 6. Typography

- **Inter Tight** SemiBold (600) for titles; **Inter** Regular (400), Medium (500) and SemiBold
  (600) for everything else. Both cover Latin and Cyrillic; they ship subset to those two
  scripts, as static weights or one variable file, whichever is smaller. Licence: SIL OFL 1.1.

| Style | Font | Size / line | Tracking | Use |
|---|---|---|---|---|
| Display | Inter Tight 600 | 76 / 76 | −3.5 % | Focused app's name on Home |
| Title | Inter Tight 600 | 40 / 44 | −3 % | "All apps" |
| Panel title | Inter Tight 600 | 34 / 37 | −3 % | "Settings" |
| Clock | Inter Tight 600 | 21 | −1 % | Top bar |
| Card word | Inter Tight 700 | 20 | +1 % | Only in mockups (real cards show the app's banner) |
| Body | Inter 500 | 16 / 22 | 0 | Hints, settings rows |
| Value | Inter 500 | 15 | 0 | Settings values, buttons |
| Small | Inter 500 | 13–14 | 0 | Date, app names under cards, help text |
| Kicker | Inter 600 | 12, capitals | +16 % | "FAVOURITES · 1 OF 6", section headers |

- Minimum text size **13 sp**; nothing thinner than Medium below 20 sp.
- Text size setting: Normal ×1.0, Large ×1.15, Extra large ×1.3. Layouts must hold at ×1.3 (longer
  words wrap or the value column narrows; the Display style may drop to 64 sp).

## 7. Components

### Top bar (Home, All apps)
- Glass pill from x 48 to 912 dp, y 24, height 52, radius 26; padding 22 dp left, 7 dp right;
  items 16 dp apart.
- Left: clock (`HH:mm` or `h:mm`) and the date in the TV's language ("lunes, 14 de diciembre"),
  baselines aligned, 10 dp apart. On All apps: a divider (1×24 dp) and "‹ Home".
- Right: theme toggle (two 32×30 dp buttons in a 3 dp-padded track, radius 15; the active one
  shows the `knob`), Settings (38 dp round icon button), and **Search** (38 dp tall pill,
  `cta`/`ctaInk`, microphone icon and the word).
- Focus on any item: `cta` fill and `ctaInk` content (the Search pill inverts to a white ring
  around it).

### Title area (Home)
- At x 48, y 128, max width 640: kicker "FAVOURITES · n OF m", the focused app's name (Display),
  and the hint "OK to open · hold OK to organise" (Body, `ink2`), 8 and 14 dp apart.
- The name crossfades (150 ms) when the focus moves.

### Favourites tray (Home)
- Glass panel from x 32 to 928, y 300, height 132, radius 30. Cards start at x 48, y 321, 18 dp
  apart, and run off the right edge when there are more than five (the tray clips them, which
  shows that the row continues). The row scrolls so the focused card stays fully inside.

### App card
- **160×90 dp**, radius 14. Banner style: the app's banner, scaled once to the exact size. Icon
  style (and any app without a banner): white at 92 %, the app's icon at 40×40 (radius 11) and
  its name (Small, SemiBold, `#15171A`) below it.
- Rest: shadow y 2, blur 6–8 (`#141E28` at 18 % light; black at 35 % dark).
- **Focused:** scale ×1.1 (from the centre), a 3 dp white ring, a soft 7 dp blue halo
  (`#8CAAFF` at 25 % light, `#AAC3FF` at 22 % dark) and a large shadow (y 18, blur 36–40). The
  focused card is drawn above its neighbours.

### "All apps" chip (Home)
- Glass pill at x 48, y 456, height 36, radius 18: chevron-down icon and "All apps" (Small 14,
  SemiBold). Focus: `cta`. OK or Down opens All apps.

### All apps
- Top bar as on Home with "‹ Home". Title "All apps" (Title) at x 48, y 96, with "20 apps · A to
  Z" (Value, `ink2`) on the same baseline.
- Glass sheet from x 32 to 928, from y 152 down past the bottom edge, radius 30.
- Grid: 5 columns of 160 dp, 16 dp gaps, starting at x 48, y 168; each cell is the card and its
  name 8 dp below (Small; `ink` at 78 %, the focused one at 100 % and SemiBold). Favourites carry a
  small filled star before the name. The grid scrolls a row at a time.

### Settings
- Glass panel on the right: x 540 to 944, y 16 to 524, radius 28, padding 26/22/0/18. Home stays
  visible behind it, its title at 35 % opacity.
- "Settings" (Panel title), then sections with a Kicker header (16 dp above, 6 below) and rows:
  height 40, radius 20, 2 dp apart; label (Body) left, value (Value, 70 %) right.
- Focused row: `cta` fill, `ctaInk` text, SemiBold label, shadow (y 8, blur 20, black at 18 %).
  A row with choices shows `‹ value ›`; left/right change it at once (and the screen behind shows
  the result). A row that opens a screen shows `›`. Help text (Small, `ink2`) appears under the
  focused row when it has some.
- The panel scrolls to keep the focused row inside it.

| Section | Row | Choices (first = default) |
|---|---|---|
| Appearance | Theme | Automatic · Light · Dark (+ hours when Automatic) |
| | Background | Photo · Glow · Plain colour |
| | Background photo | Mist & Peak · Agave |
| | Cards | Banner · Icon |
| | Text size | Normal · Large · Extra large |
| | Animations | Full · Reduced |
| Home | Favourites and order | opens the organise mode |
| | Hidden apps | opens a list to show them again |
| Clock | Format | 24 h · 12 h (default from the TV's setting) |
| | Date | Shown · Hidden |
| Language | Language | Same as the TV · English · Español · Русский |
| System | TV settings | opens the TV's own settings |
| | About Maxx Launcher | version, licences, photo credits |

The Settings button and "TV settings" can never be hidden or removed (brief: guard).

### App options menu and organise mode
- **Hold OK** (≥ 600 ms) or the Menu key on a card opens a menu beside it: `solid` panel, radius
  22, padding 8, 250 dp wide, rows of 40 dp (radius 20). Items: Move · Remove from favourites (or
  Add to favourites) · Hide · App info. The focused item takes `cta`.
- **Move:** the card stays lifted, round 28 dp `cta` buttons with arrows appear 10 dp to each
  side, the other cards drop to 45 % opacity, and the title area reads "ORGANISE FAVOURITES · n OF
  m", "Move Max", "← → to move · OK to drop it here · Back to cancel". Left/right swap it with its
  neighbour (180 ms slide).

## 8. Focus and remote

- Home opens with the focus on the first favourite (after "Back" from an app, on the app that
  was open).
- Home screen: left/right move along the tray (no wrap); Up goes to the top bar (to the item
  nearest above); Down goes to the "All apps" chip. In the top bar, Down returns to the tray.
- Back on Home does nothing; the Home key on Home moves the focus to the first favourite.
- All apps: arrows move in the grid; Up from the first row goes to the top bar; Back returns Home.
- Settings: Up/Down between rows, Left/Right change a value, OK opens a `›` row, Back closes.
- The remote's microphone keeps opening the TV's assistant as before; the Search button opens the
  same voice search.

## 9. Motion

| What | Duration | Curve |
|---|---|---|
| Focus scale and shadow | 180 ms | decelerate |
| Title crossfade | 150 ms | linear |
| Glow crossfade | 250 ms | linear |
| Settings panel in / out | 250 ms | decelerate / accelerate |
| All apps in / out | 250 ms (slide up 24 dp + fade) | decelerate |
| Move a card | 180 ms | standard |
| Theme change | 400 ms crossfade | linear |

- **Idle = 0 frames per second.** No ambient motion, no parallax, no animated photo. The clock
  redraws once a minute, only its own area.
- **Reduced animations:** no scaling transitions (the focused card is drawn lifted at once),
  crossfades only, slides become fades.

## 10. Text in three languages

Android string resources (`values`, `values-es`, `values-ru`); Russian plurals use `<plurals>`.

| Key | English | Español | Русский |
|---|---|---|---|
| search | Search | Buscar | Поиск |
| settings | Settings | Ajustes | Настройки |
| all_apps | All apps | Todas las apps | Все приложения |
| home | Home | Inicio | Главная |
| theme_light / theme_dark | Light theme / Dark theme | Tema claro / Tema oscuro | Светлая тема / Тёмная тема |
| favourites_position | FAVOURITES · %1$d OF %2$d | FAVORITAS · %1$d DE %2$d | ИЗБРАННОЕ · %1$d ИЗ %2$d |
| home_hint | OK to open · hold OK to organise | OK para abrir · mantén pulsado OK para organizar | OK — открыть · удерживайте OK, чтобы упорядочить |
| apps_count (plural) | %d apps · A to Z | %d apps · de la A a la Z | %d приложение / приложения / приложений · от А до Я |
| options | OPTIONS | OPCIONES | ПАРАМЕТРЫ |
| options_hint | Choose with OK · Back to close | Elige con OK · Atrás para cerrar | Выберите кнопкой OK · «Назад» — закрыть |
| move | Move | Mover | Переместить |
| add_favourite / remove_favourite | Add to favourites / Remove from favourites | Añadir a favoritas / Quitar de favoritas | Добавить в избранное / Убрать из избранного |
| hide | Hide | Ocultar | Скрыть |
| app_info | App info | Información de la app | О приложении |
| organise_position | ORGANISE FAVOURITES · %1$d OF %2$d | ORGANIZAR FAVORITAS · %1$d DE %2$d | ИЗБРАННОЕ: ПОРЯДОК · %1$d ИЗ %2$d |
| move_title | Move %s | Mover %s | Переместить %s |
| move_hint | ← → to move · OK to drop it here · Back to cancel | ← → para mover · OK para dejarla aquí · Atrás para cancelar | ← → — переместить · OK — оставить здесь · «Назад» — отменить |
| appearance | APPEARANCE | APARIENCIA | ОФОРМЛЕНИЕ |
| theme | Theme | Tema | Тема |
| theme_auto / light / dark | Automatic / Light / Dark | Automático / Claro / Oscuro | Автоматически / Светлая / Тёмная |
| theme_auto_help | Automatic: light from %1$s to %2$s, dark the rest of the time. You can change the hours. | Automático: claro de %1$s a %2$s y oscuro el resto. Las horas se pueden cambiar. | Автоматически: светлая с %1$s до %2$s, в остальное время тёмная. Часы можно изменить. |
| background | Background | Fondo | Фон |
| bg_photo / glow / plain | Photo / Glow / Plain colour | Foto / Resplandor / Color liso | Фото / Свечение / Однотонный |
| background_photo | Background photo | Foto de fondo | Фотография фона |
| photo_mist_peak / agave | Mist & Peak / Agave | Niebla y Cumbre / Agave | Туман и вершина / Агава |
| cards | Cards | Tarjetas | Карточки |
| cards_banner / icon | Banner / Icon | Banner / Icono | Баннер / Значок |
| text_size | Text size | Tamaño del texto | Размер текста |
| text_normal / large / xlarge | Normal / Large / Extra large | Normal / Grande / Muy grande | Обычный / Крупный / Очень крупный |
| animations | Animations | Animaciones | Анимация |
| anim_full / reduced | Full / Reduced | Completas / Reducidas | Полная / Уменьшенная |
| home_section | HOME | INICIO | ГЛАВНЫЙ ЭКРАН |
| favourites_order | Favourites and order | Favoritas y orden | Избранное и порядок |
| hidden_apps | Hidden apps | Apps ocultas | Скрытые приложения |
| clock | CLOCK | RELOJ | ЧАСЫ |
| clock_format | Format | Formato | Формат |
| date | Date | Fecha | Дата |
| date_shown / hidden | Shown / Hidden | Visible / Oculta | Показывать / Скрывать |
| language_section / language | LANGUAGE / Language | IDIOMA / Idioma | ЯЗЫК / Язык |
| language_tv | Same as the TV | Como la TV | Как на телевизоре |
| system | SYSTEM | SISTEMA | СИСТЕМА |
| tv_settings | TV settings | Ajustes de la TV | Настройки телевизора |
| about | About Maxx Launcher | Acerca de Maxx Launcher | О Maxx Launcher |
| search_unavailable | Voice search is not available on this TV | La búsqueda por voz no está disponible en esta TV | Голосовой поиск недоступен на этом телевизоре |

Dates and times are formatted by Android for the chosen language, never by hand.

## 11. Assets and size

- APK target **< 2 MB** (raised from 1 MB on 14-12-2026 to ship the photos): three photos
  (~600 KB), fonts subset to Latin + Cyrillic (~300 KB), code and icons.
- Icons: line icons drawn as vector drawables (microphone, gear, sun, moon, chevrons, star), 1.8–2.2
  dp strokes, round caps; from an open-licence set (Material Symbols, Apache 2.0) or drawn for the
  project. No icon from Apple, Sony or other products.

## 12. Out of v0.2

Live TV and inputs, "continue watching", weather, profiles, notifications, the user's own
background photo, real-time refraction.
