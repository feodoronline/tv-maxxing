# Maxx Launcher: visual specification (phase L1)

The source of truth for phases L3 and L4. It follows the brief (`docs/design-brief.md`) and the
mockups the user approved on 14-12-2026 (kept in a private design canvas; the screens are
described here in full). All sizes are in dp on a **960×540 dp** canvas (1920×1080 px at density
320); text sizes are in sp and follow the "text size" setting.

## 1. Direction

Calm and deep: a full-screen nature photo, frosted-glass panels on top of it, bold geometric
type, and one clear focus. Light theme by day, dark by night. Nothing moves while nobody touches
the remote.

## 2. Canvas and safe area

- **Text and focusable items** stay inside the safe area: **48 dp** from the left and right
  edges, **24 dp** from the top, **27 dp** from the bottom. A focused item, its ring included
  (not its halo or shadow), is always fully inside it, with one exception: a focused card grows
  ×1.1 from its centre, so the first card's ring reaches 11 dp into the left margin.
- **Glass panels and scrolling content** may run to or past the screen edges: the tray and the
  All-apps sheet bleed off the edge, so a partly visible card or row shows that there is more.
- One screen at a time: Home, All apps, and Settings (a panel over Home).

## 3. Colour and themes

Two themes. **Automatic** (the default) is light from **07:00 to 20:00** and dark the rest of the
time; the user can change both hours in Settings. The switch is applied when Home is next shown
(or the TV wakes), never while it sits idle.

The sun/moon toggle in the top bar switches the theme **until the next scheduled change**; it
does not turn "automatic" off. Only Settings → Theme fixes Light or Dark for good.

| Token | Light | Dark | Use |
|---|---|---|---|
| `ink` | `#15171A` | `#F5F6F8` | Main text, icons, focus ring |
| `ink2` | `#15171A` at 72 % | `#F5F6F8` at 74 % | Secondary text, labels |
| `glass` | white at **70 %** | `#16181E` at 42 % | Glass panel tint |
| `glassLine` | white at 70 % | white at 16 % | 1 dp panel border, dividers |
| `glassHighlight` | white at 85 % | white at 14 % | 1 dp inner line along the top edge |
| `glassShadow` | `#141E28` at 14 %, y 10, blur 30 | black at 30 %, y 10, blur 30 | Panel shadow |
| `solid` | `#FAFAFC` at 94 % | `#282A32` at 92 % | Menus that must stay readable over cards |
| `cta` / `ctaInk` | `#15171A` / white | `#F5F6F8` / `#15171A` | Search button, focused row, focused top-bar item |
| `toggleBg` / `knob` | `#15171A` at 8 % / white | black at 25 % / white at 24 % | Theme toggle |
| `scrim` | white 85 % → 0 at 80 %, 100° | black 60 % → 0 at 75 %, 100° | Over the photo, behind the title area |

**Contrast target:** 4.5:1 for every text below 24 sp, 3:1 above, over every photo. Measured on
the three photos at review time (Gaussian blur, these tints): white at 40 % glass left `ink2` near
3:1 over the dark rocks of the mist photo, hence 70 % (about 4.85:1) and the stronger scrims.
**L3 must measure it on the TV** (screenshots, every screen, both themes, all photos) and raise
the tint or the `ink2` opacity where a text falls short. Measured on the BRAVIA: the hint ran
onto the snow of the peak photo at about 2:1. A soft glow on the letters was not enough, so a
**title veil** sits behind the title block: an oval in the `textShadow` colour (black in dark,
white in light; 55 % and 65 % opaque in its middle 60 %, fading out past the block's edges, 140
dp beyond the text sideways and 150 dp tall). Measured on the BRAVIA: the hint at ≥ 4.8:1 in
dark and ≥ 6:1 in light. Text on the photo also keeps a 12 dp glow, and resting names under
cards in dark use `ink` at 92 %.

## 4. Backgrounds

Chosen in Settings → Background. **Photo** is the default.

| Option | Light theme | Dark theme |
|---|---|---|
| Photo: Mist & Peak (default) | Misty mountain ranges | Snowy peak against a night sky |
| Photo: Agave | Misty mountain ranges | Deep blue agave leaves |
| Glow | `#F2F1EE` + glow | `#111114` + glow |
| Plain colour | `#F2F1EE` | `#111114` |

- **Photos** fill the screen. They are exported to 1920×1080 WebP (about 200 KB each) with these
  vertical crop positions, which keep the approved framing: mist **60 %**, peak **35 %**, agave
  **50 %** (0 % = top). Sources: Unsplash photos `MbwSUM8dtGA` (Aleš Krivec, mist), `uR6dIgDnt38`
  (Alessio Soggetti, peak), `eHIJD9CW7RE` (Donald Giannatti, agave), under the **Unsplash
  License**. They are **not** covered by the repository's MIT licence: they live in their own
  folder with a `LICENSE` note, and "About" credits them. Before shipping (L3), check on each photo's
  page that it is a free Unsplash photo, not Unsplash+.
- **Glow:** a radial gradient in the focused app's main colour (ellipse 58 % × 70 % of the
  screen, centred at 72 % × 34 %), at 22 % opacity in light and 34 % in dark, fading out at 72 %
  of its radius. It crossfades in 250 ms when the focus moves. The colour is the banner's dominant
  colour, computed once per app and cached.
- "Background photo" appears in Settings only while Background is Photo.

## 5. Glass

Frosted glass, never "liquid" refraction (it would keep the GPU busy all the time).

- The background photo is blurred **once**, on a background thread: Gaussian blur with
  **σ = 24 dp**, then saturation **×1.6**, done on a copy reduced to 1/8 size (σ 6 px there, at density 2) and
  kept small: it is drawn scaled up, which costs nothing and looks the same. (It is computed in
  memory each time the photo is loaded: on a 240×135 copy it takes a few milliseconds, so a disk
  cache was not worth it.)
- A glass panel draws, in order: its rounded-rect clip, the matching part of the blurred photo,
  the `glass` tint, a 1 dp `glassLine` border, a 1 dp `glassHighlight` line along the top inner
  edge, and the `glassShadow` under it. Nothing is recomputed while idle.
- With the Glow or Plain backgrounds, glass is the tint, border and shadow only.
- **Memory (check in L3):** one 1920×1080 ARGB photo is 8.3 MB, two during a theme crossfade.
  Against the < 40 MB target, prefer a hardware bitmap (Android 8+), and if needed crossfade from
  the small blurred copy instead of the full photo.

## 6. Typography

- **Inter Tight** SemiBold (600) and Bold (700) for titles; **Inter** Medium (500) and SemiBold
  (600) for everything else. No Regular or lighter weight is used. Both families cover Latin and
  Cyrillic; they ship subset to those two scripts, as static weights or variable files,
  whichever is smaller. Licence: SIL OFL 1.1.

| Style | Font | Size / line | Tracking | Use |
|---|---|---|---|---|
| Display | Inter Tight 600 | 76 / 76 | −3.5 % | Focused app's name on Home |
| Title | Inter Tight 600 | 40 / 44 | −3 % | "All apps" |
| Panel title | Inter Tight 600 | 34 / 37 | −3 % | "Settings" and its sub-pages |
| Clock | Inter Tight 600 | 21 | −1 % | Top bar |
| Body | Inter 500 | 16 / 22 | 0 | Hints, settings rows, menu items |
| Value | Inter 500 | 15 | 0 | Settings values, "20 apps · A to Z" |
| Button | Inter 600 | 15 | 0 | Search |
| Small | Inter 500 | 13–14 | 0 | Date, app names under cards, help text, chip |
| Kicker | Inter 600 | 13, capitals | +16 % | "FAVOURITES · 1 OF 6", section headers |

- Minimum text size **13 sp**; nothing thinner than Medium.
- Text size setting: Normal ×1.0, Large ×1.15, Extra large ×1.3 for every style **except
  Display, Title and Panel title**, which grow ×1.0 / ×1.1 / ×1.15 (they are already large).
  Layouts must hold at the largest setting: rows grow in height, values wrap under the label.
- **Long names:** the Display name stays on one line; if it does not fit 640 dp it shrinks in
  steps down to 48 sp, and below that it is cut with an ellipsis. The same rule (one line,
  ellipsis) applies to names under cards and in settings rows.

## 7. Components

### Top bar (Home, All apps)
- Glass pill from x 48 to 912 dp, y 24, height 52, radius 26; padding 22 dp left, 7 dp right;
  items 16 dp apart.
- Left: clock (`HH:mm` or `h:mm`) and the date in the TV's language ("lunes, 14 de diciembre"),
  baselines aligned, 10 dp apart. On All apps: a divider (1×24 dp) and a focusable "‹ Home"
  that does what Back does.
- Right: theme toggle (two 32×30 dp buttons, radius 15, 2 dp apart, in a track with 3 dp
  padding and radius 18; the active one shows the `knob`), Settings (38 dp round icon button),
  and **Search** (38 dp tall pill, `cta`/`ctaInk`, microphone icon and the word, Button style).
- **Focus:** the toggle buttons and Settings take a `cta` fill with `ctaInk` content. Search,
  already filled, gets a 3 dp `ink` ring 2 dp outside it and grows ×1.06. While the focus is in
  the top bar, no card is lifted; the title area keeps the last focused app.

### Title area (Home)
- At x 48, y 128, max width 640: kicker "FAVOURITES · n OF m", the focused app's name (Display),
  and the hint "OK to open · hold OK to organise" (Body, `ink2`), 8 and 14 dp apart. It sits on
  the scrim, not on glass.
- The name crossfades (150 ms) when the focus moves.

### Favourites tray (Home)
- Glass panel from x 32, y 300, height 132, radius 30, running **past the right edge** of the
  screen. Cards start at x 48, y 321, **16 dp** apart: five fit in the safe area (the fifth ends at
  x 912) and the sixth peeks in at x 928.
- **Scrolling:** the focused card never sits in the fifth slot unless it is the last favourite:
  moving right from the fourth slot scrolls the row one card (180 ms) instead.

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
- Top bar as on Home, with "‹ Home". Title "All apps" (Title) at x 48, y 96, with "20 apps · A to
  Z" (Value, `ink2`) on the same baseline.
- Glass sheet from x 32 to 928, from y 152 down past the bottom edge, radius 30.
- Grid: 5 columns of 160 dp, 16 dp between columns and 14 dp between rows, starting at x 48,
  y 168. Each cell is the card and its name 8 dp below (Small; `ink` at 78 %, the focused one at
  100 % and SemiBold). Favourites carry a small filled star before the name (accessible label
  "Favourite"). The grid scrolls a row at a time; a row below the safe area is only a preview.
- Hold OK (or Menu) on an app opens the options menu with "Add to favourites" or "Remove from
  favourites", Hide and App info (no Move here).

### Settings
- Glass panel on the right: x 540 to 944, y 16 to 524, radius 28, padding 26 dp top, 32 right,
  18 left, so rows end at x 912. Behind it Home stays drawn at **35 % opacity** (title area and
  tray); the top bar is hidden while the panel is open.
- "Settings" (Panel title), then sections with a Kicker header (16 dp above, 6 below) and rows:
  height 40, radius 20, 2 dp apart; label (Body) left, value (Value, 70 %) right.
- Focused row: `cta` fill, `ctaInk` text, SemiBold label, shadow (y 8, blur 20, black at 18 %).
  A row with choices shows `‹ value ›`; left/right change it at once (and Home behind shows the
  result). A row that opens a sub-page shows `›`. Help text (Small, `ink2`) appears under the
  focused row when it has some.
- **Sub-pages** (Hidden apps, About) replace the panel's content: their name as Panel title
  with a `‹` before it; Back returns to the list, on the row that opened it.
- The panel scrolls to keep the focused row inside it.

| Section | Row | Choices (first = default) |
|---|---|---|
| Appearance | Theme | Automatic · Light · Dark |
| | Light from *(only when Automatic)* | 07:00, in 30-minute steps |
| | Dark from *(only when Automatic)* | 20:00, in 30-minute steps |
| | Background | Photo · Glow · Plain colour |
| | Background photo *(only when Photo)* | Mist & Peak · Agave |
| | Cards | Banner · Icon |
| | Text size | Normal · Large · Extra large |
| | Animations | Full · Reduced |
| Home | Favourites and order | value "6 apps"; closes Settings and opens the options menu on the first favourite |
| | Hidden apps | value "2"; opens the Hidden apps sub-page |
| Clock | Format | 24 h · 12 h (default from the TV's setting) |
| | Date | Shown · Hidden |
| Language | Language | Same as the TV · English · Español · Русский |
| System | TV settings | opens the TV's own settings |
| | About Maxx Launcher | opens the About sub-page |

- **Hidden apps** sub-page: one row per hidden app (its name) with the value "Show"; OK shows it
  again and removes the row. With none: "No hidden apps. Hold OK on an app to hide it."
- **About** sub-page, as rows of text: version; "Free software · MIT licence · source:
  github.com/feodoronline/tv-maxxing"; "Fonts: Inter and Inter Tight, SIL Open Font License";
  "Photos: Aleš Krivec, Alessio Soggetti, Donald Giannatti · Unsplash License".
- **Guard:** the Settings button and the "TV settings" row can never be hidden or removed.

### App options menu and organise mode
- **Hold OK** (≥ 600 ms) or the Menu key on a card opens the menu: `solid` panel with a 1 dp
  `glassLine` border, shadow y 18, blur 44, black at 28 %, radius 22, padding 8, 250 dp wide,
  rows of 40 dp (radius 20). Items: Move · Remove from favourites · Hide · App info. The focused
  item takes `cta`. The title area reads "OPTIONS", the app's name, and "Choose with OK · Back
  to close".
- **Placement:** to the right of the card (8 dp past its focused ring), vertically centred on
  it. If it would leave the safe area it goes to the left instead, and it is moved up or down to
  stay inside.
- **Move:** the card stays lifted, round 28 dp `cta` buttons with arrows appear 10 dp to each
  side, the other cards drop to 45 % opacity, and the title area reads "ORGANISE FAVOURITES · n OF
  m", "Move Max", "← → to move · OK to drop it here · Back to cancel". Left/right swap it with its
  neighbour (180 ms slide).

## 8. States

- **First run:** favourites are the installed apps from a short built-in list, in this order:
  Netflix, YouTube, Max, Prime Video, Disney+, Apple TV, up to six. The rest go to All apps.
- **No favourites:** the tray shows one glass placeholder card (160×90, `glassLine` dashed
  border, a "+" and "Add favourites"); OK opens All apps. The title area reads "Maxx Launcher"
  and "Hold OK on an app in All apps to add it to your favourites".
- **App without a banner:** icon-style card (section 7).
- **App removed while shown:** its card disappears; the focus moves to the next card (or the
  previous one if it was the last).
- **Voice search unavailable:** pressing Search shows a short message (Small, on a glass pill
  above the tray, 3 s): "Voice search is not available on this TV".

## 9. Focus and remote

- Home opens with the focus on the first favourite (after Back from an app, on the app that was
  open).
- Home: left/right move along the tray (no wrap); **Up goes to Search**; Down goes to the "All
  apps" chip. In the top bar, left/right move between its items and Down returns to the tray.
- Back on Home does nothing; the Home key on Home moves the focus to the first favourite.
- All apps: arrows move in the grid; Up from the first row goes to the top bar; Back returns Home.
- Settings: Up/Down between rows, Left/Right change a value, OK opens a `›` row, Back closes (or
  leaves a sub-page).
- The remote's microphone keeps opening the TV's assistant as before; the Search button opens the
  same voice search.

## 10. Motion

| What | Duration | Curve |
|---|---|---|
| Focus scale and shadow | 180 ms | decelerate |
| Tray scroll | 180 ms | standard |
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

## 11. Text in three languages

Android string resources (`values`, `values-es`, `values-ru`). Counts use `<plurals>` in every
language (Russian has three forms).

| Key | English | Español | Русский |
|---|---|---|---|
| search | Search | Buscar | Поиск |
| settings | Settings | Ajustes | Настройки |
| all_apps | All apps | Todas las apps | Все приложения |
| home | Home | Inicio | Главная |
| theme_light / theme_dark | Light theme / Dark theme | Tema claro / Tema oscuro | Светлая тема / Тёмная тема |
| favourite | Favourite | Favorita | Избранное |
| favourites_position | FAVOURITES · %1$d OF %2$d | FAVORITAS · %1$d DE %2$d | ИЗБРАННОЕ · %1$d ИЗ %2$d |
| home_hint | OK to open · hold OK to organise | OK para abrir · mantén pulsado OK para organizar | OK — открыть · удерживайте OK, чтобы упорядочить |
| apps_count (plurals) | %d app / %d apps · A to Z | %d app / %d apps · de la A a la Z | %d приложение / приложения / приложений · от А до Я |
| favourites_count (plurals) | %d app / %d apps | %d app / %d apps | %d приложение / приложения / приложений |
| no_favourites_title | Maxx Launcher | Maxx Launcher | Maxx Launcher |
| no_favourites_hint | Hold OK on an app in All apps to add it to your favourites | Mantén pulsado OK sobre una app en Todas las apps para añadirla a favoritas | Удерживайте OK на приложении в разделе «Все приложения», чтобы добавить его в избранное |
| add_favourites | Add favourites | Añadir favoritas | Добавить избранное |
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
| light_from / dark_from | Light from / Dark from | Claro desde / Oscuro desde | Светлая с / Тёмная с |
| background | Background | Fondo | Фон |
| bg_photo / glow / plain | Photo / Glow / Plain colour | Foto / Resplandor / Color liso | Фото / Свечение / Однотонный |
| background_photo | Background photo | Foto de fondo | Фоновое фото |
| photo_mist_peak / agave | Mist & Peak / Agave | Niebla y Cumbre / Agave | Туман и вершина / Агава |
| cards | Cards | Tarjetas | Карточки |
| cards_banner / icon | Banner / Icon | Banner / Icono | Баннер / Значок |
| text_size | Text size | Tamaño del texto | Размер текста |
| text_normal / large / xlarge | Normal / Large / Extra large | Normal / Grande / Muy grande | Обычный / Крупный / Очень крупный |
| animations | Animations | Animaciones | Анимация |
| anim_full / reduced | Full / Reduced | Completas / Reducidas | Полная / Упрощённая |
| home_section | HOME | INICIO | ГЛАВНЫЙ ЭКРАН |
| favourites_order | Favourites and order | Favoritas y orden | Избранное и порядок |
| hidden_apps | Hidden apps | Apps ocultas | Скрытые приложения |
| show_again | Show | Mostrar | Показать |
| no_hidden_apps | No hidden apps. Hold OK on an app to hide it. | No hay apps ocultas. Mantén pulsado OK sobre una app para ocultarla. | Скрытых приложений нет. Удерживайте OK на приложении, чтобы скрыть его. |
| clock | CLOCK | RELOJ | ЧАСЫ |
| clock_format | Format | Formato | Формат |
| clock_24 / clock_12 | 24 h / 12 h | 24 h / 12 h | 24 ч / 12 ч |
| date | Date | Fecha | Дата |
| date_shown / hidden | Shown / Hidden | Visible / Oculta | Показывать / Скрывать |
| language_section / language | LANGUAGE / Language | IDIOMA / Idioma | ЯЗЫК / Язык |
| language_tv | Same as the TV | Como la TV | Как на телевизоре |
| system | SYSTEM | SISTEMA | СИСТЕМА |
| tv_settings | TV settings | Ajustes de la TV | Настройки телевизора |
| about | About Maxx Launcher | Acerca de Maxx Launcher | О Maxx Launcher |
| about_version | Version %s | Versión %s | Версия %s |
| about_licence | Free software · MIT licence · source: %s | Software libre · licencia MIT · código: %s | Свободная программа · лицензия MIT · исходный код: %s |
| about_fonts | Fonts: Inter and Inter Tight, SIL Open Font License | Fuentes: Inter e Inter Tight, SIL Open Font License | Шрифты: Inter и Inter Tight, SIL Open Font License |
| about_photos | Photos: %s · Unsplash License | Fotos: %s · Unsplash License | Фото: %s · Unsplash License |
| search_unavailable | Voice search is not available on this TV | La búsqueda por voz no está disponible en esta TV | Голосовой поиск недоступен на этом телевизоре |

Dates and times are formatted by Android for the chosen language, never by hand.

## 12. Assets and size

- APK target **< 2 MB** (raised from 1 MB on 14-12-2026 to ship the photos): three photos
  (~600 KB), fonts subset to Latin + Cyrillic (~300 KB), code and icons.
- Icons: line icons drawn as vector drawables (microphone, gear, sun, moon, chevrons, star,
  plus), 1.8–2.2 dp strokes, round caps; from an open-licence set (Material Symbols, Apache 2.0)
  or drawn for the project. No icon from Apple, Sony or other products.

## 13. Out of v0.2

Live TV and inputs, "continue watching", weather, profiles, notifications, the user's own
background photo, real-time refraction.
