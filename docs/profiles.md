# App profiles

A profile says which apps `bravia-maxx debloat` may disable on a TV, and why. Profiles are
plain TOML files in [`profiles/`](../profiles):

- `common.toml`: apps that are safe to disable on every Sony BRAVIA with Android TV. Always used.
- `models/<family>.toml`: apps of one family of models. Used only when the TV's product name
  matches. If no model profile matches, only `common.toml` is used, and the user is told.

Nothing is ever uninstalled: apps are disabled for the TV's user (`pm disable-user`) and
`bravia-maxx restore` enables them again.

## Format

```toml
[match]                              # model profiles only; common.toml has no [match]
product = ["BRAVIA_ATV3_4K_EU"]      # ro.product.name of the TV (see below)
android = ["9"]                      # Android versions; leave it out for any
tested_on = ["KD-65AG8"]             # models you checked it on

[[app]]
package = "tv.samba.ssm"             # Android package name
category = "tracking"                # tracking | ads | bloat | launcher
risk = "safe"                        # safe (default) | caution
reason.en = "Samba TV: recognises what is on screen (ACR) to target advertising."
reason.es = "Samba TV: reconoce lo que se ve en pantalla (ACR) para dirigir publicidad."
reason.ru = "Samba TV: распознаёт изображение на экране (ACR) для таргетированной рекламы."
```

- **category:** `tracking` (sends data about you or the TV), `ads` (adverts and sponsored
  content), `bloat` (useless or discontinued apps), `launcher` (a home screen).
- **risk:** `caution` is for apps some people need (for example YouView in the UK). They are only
  disabled with `--include-caution`.
- **reason:** the user reads it before accepting, so say what the app does in plain words.
  English is required; Spanish and Russian are shown when present, English otherwise.
- **launcher** apps are never disabled while they are the home screen, or when no other home
  screen is in use, so the TV always keeps one.

Unknown fields, invalid package names, empty reasons and duplicate packages are rejected.

## Adding your model

1. Find the product name and the apps of your TV:

   ```bash
   bravia-maxx doctor --json      # "product" under "device", e.g. BRAVIA_ATV3_4K_EU
   bravia-maxx apps --all         # every installed app and its state
   ```

2. Copy a profile from `profiles/models/` and change `[match]` and the apps. List only apps you
   are sure about, and give a reason for each.
3. Try it without changing anything on the TV:

   ```bash
   bravia-maxx debloat --dry-run --profile my-model.toml
   ```

4. Disable the apps on your TV and use it for a few days: Netflix, YouTube, live TV, inputs,
   the remote's buttons, software updates. Then open a pull request with the profile and the
   models you tested it on.
