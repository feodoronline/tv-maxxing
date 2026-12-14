# Maxx Launcher: design brief (phase L0)

What the home screen must be, for whom, and what it takes from the references. The visual
specification and the mockups come next, in `docs/design.md` (phase L1). Nothing visual is coded
before L1 is approved.

## Who uses it

- A Sony BRAVIA KD-65AG8 (65", Android TV 9, 2 GB of RAM) in a family living room.
- **Mainly older adults**, plus a younger user now and then, in Spanish and Russian. The interface
  follows the TV's language by default (en/es/ru) and can be overridden in settings.
- Watched from the sofa, about 3 m away, with the Sony remote (D-pad, OK, Back, Home, microphone).

Consequences: everything must be readable at 3 m and obvious with only arrows and OK. Few
choices on screen, a focus that cannot be missed, and nothing that moves on its own.

## What they do with it

- **Apps used:** about six streaming apps, international (Netflix, Max, YouTube) and in Russian,
  some of them installed by hand and without a TV banner. About 25 more are installed and used
  rarely.
- **Not used:** live TV, HDMI inputs, "continue watching" rows.
- **Voice search:** used now and then.

## Scope of v0.2

In:
- **Favourite apps** in one row, in the order the user chooses, and **all apps** one step away.
- **Voice search** button on screen (the remote's microphone keeps working as before).
- **Settings with as much personalisation as possible**, plus a shortcut to the TV's own
  settings. At least: theme (light / dark / automatic), which apps are favourites and their
  order, hidden apps, clock (12/24 h, date on or off), background style, card style (banner or
  icon), text size, reduced motion, language (follow the TV or choose en/es/ru).
  **Guard:** the launcher's settings and the TV-settings shortcut are always reachable and can
  never be hidden; the settings live off the home screen, behind one button.
- **Themes: light, dark and automatic; automatic by default.** Automatic is light by day and
  dark in the evening, because a near-white 65" screen is blinding in a dark room. With no
  Internet and no location there is no sunset time: it goes by fixed hours that the user can
  change (L1 proposes them). The switch is applied when the home screen is next shown, never
  while it sits idle.
- **Background chosen in settings;** by default a nature photo (one for the light theme, one
  for the dark), under frosted-glass panels. The glow in the focused app's colour is an option.
- Clock (and date) in a corner.

Out of v0.2: live TV and inputs, "continue watching" and any content from other apps, profiles,
notifications, anything that needs the Internet (see weather below).

## Constraints

- **Privacy:** no Internet permission, no analytics, no advertising ID. This rules out weather,
  which three of the references show: it would need the Internet and the location.
- **Performance:** 0 frames per second when nobody touches the remote, < 40 MB of memory,
  < 400 ms to appear when Home is pressed, APK < 2 MB (see `PLAN.md`).
- **Canvas:** 960×540 dp (1920×1080 px at density 320). TV overscan: keep content inside a safe
  margin of 48 dp on the sides, 24 dp at the top and 27 dp at the bottom.
- **Artwork available:** only what each app provides: a 16:9 banner (320×180 px at this
  density, that is 160×90 dp; not every app has one, sideloaded apps often don't), a square icon,
  and its name. No posters, no titles of films or series. Cards are at most 160×90 dp at rest,
  so banners are not upscaled; the focus growth is the only enlargement.
- **Fonts and APK size:** the APK < 2 MB target wins. Inter and Inter Tight are subset to Latin and Cyrillic
  with only the weights used; if that still does not fit, the system font (which covers
  Cyrillic) is used.
- **Inspiration, not copies:** no assets, icons or fonts from Apple, Sony, PlayStation or any
  other product. Fonts must be free to ship in the APK (for example Inter, OFL).

## What the references say

> **Superseded in part:** a second set of references (glass navigation pills, liquid-glass type,
> nature photos) moved the direction to photo backgrounds, frosted glass and bold geometric type.
> What follows describes the first set; `docs/design.md` is the current direction.

The user's references (kept locally in `design-refs/`, not published) are all **light**. What
they have in common, and what we take:

1. **Calm, light surfaces.** Off-white and pearl-grey backgrounds, a lot of empty space, very
   little on screen at once.
2. **Focus by depth.** The selected item grows and lifts with a soft, wide shadow; the rest stays
   flat. Its name appears below it only when focused.
3. **Round, outlined controls.** Small circular buttons with thin line icons for secondary
   actions (search, settings), separate from the apps.
4. **Soft colour light.** A diffuse pastel glow in the background, sometimes behind frosted
   glass. Here it can take the main colour of the focused app's banner, so the screen changes
   mood gently as you move, without loading any image.
5. **Thin, quiet typography** with small spaced capitals for labels, and one large, confident
   heading when there is something to say.
6. **Apps as light, floating cards** carrying their logo: some white, some in the brand's
   colour, all lifted slightly off the background.

What we do not take, or adapt:
- Content heroes (film posters, episodes, prices): there is no content data, by design.
- Weather, profiles, notifications: out of scope, or impossible without the Internet.
- **Text that is too small and too thin:** fine on a design board, unreadable at 3 m for older
  eyes. The thin style stays for large text only; small text gets a regular weight and a
  minimum size, both fixed in L1.

## Decisions (14-12-2026)

1. **Name:** Maxx Launcher (package `dev.tvmaxxing.launcher`).
2. **Default theme:** automatic (light by day, dark in the evening); light and dark can be fixed
   in settings.
3. **Background:** chosen in settings; the glow from the focused app's colour by default.
   *Changed after the second set of references:* a photo by default (mist by day, a snowy peak
   by night, an agave as the alternative), frosted glass (no real-time refraction), and the APK
   limit raised to 2 MB to ship the photos. See `docs/design.md`.
