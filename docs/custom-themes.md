# Custom Themes

SceneDeck themes are light/dark-aware theme families. The color mode setting
controls which side of a theme is active:

- `System`: follow libadwaita and the desktop color preference.
- `Light`: force the selected theme family's light variant.
- `Dark`: force the selected theme family's dark variant.

Custom CSS follows the same rule. Configure a light CSS file and a dark CSS file
in Settings so SceneDeck can load the matching file when the effective color
scheme changes.

## Built-In Themes

Built-in themes are compiled into the app from `resources/themes/`. Each theme
has a light and dark CSS file. The current built-in theme families are:

- `adwaita-default`
- `scenedeck-dark`
- `scenedeck-light`
- `obs`
- `obsidian`
- `nord`
- `dracula-inspired`
- `solarized-dark`
- `high-contrast`
- `stream-red`
- `studio-purple`
- `ubuntu-violet`

`obs` is a libadwaita reading of OBS Studio's own default look, so SceneDeck and
OBS sit side by side without clashing. Its accent is OBS's selection blue,
darkened slightly: OBS's `#3a7ebf` reaches only 4.27:1 against white, and the
accent carries button and scope-tag text here. In the dark variant the accent
(`#397aaa`) keeps 3:1 against the window and page surface but only 2.6:1 against
the lighter card color: no blue that carries white text at 4.5:1 can also reach
3:1 on that card. Checked boxes on cards still show a 4.6:1 white check mark.

The built-in CSS is intentionally an overlay on top of libadwaita and the base
SceneDeck CSS. It should not replace GTK fundamentals such as accessible focus
rings or readable text contrast.

Override only the `@scenedeck_*` colors. The base stylesheet maps libadwaita's
own colors (`@accent_bg_color`, `@window_bg_color` and the rest) onto them, so
check buttons, switches, dialogs and other stock widgets follow your palette.
Do not define a palette color from one of those libadwaita names: it loops back
through the mapping, and SceneDeck refuses the stylesheet. See
[Theme CSS Reference](theme-css-reference.md#stock-widgets).

## User CSS

A source build, tarball or AppImage can read custom CSS from anywhere your user
account can read. Suggested locations:

```text
$XDG_CONFIG_HOME/scenedeck/themes/my-theme-light.css
$XDG_CONFIG_HOME/scenedeck/themes/my-theme-dark.css
```

The Snap and Flatpak builds can read fewer folders; see
[Snap and Flatpak](#snap-and-flatpak).

In Settings:

1. Choose a built-in theme family.
2. Keep Color scheme on `System` unless you want to force one side.
3. Enable Custom CSS.
4. Set Custom light CSS path.
5. Set Custom dark CSS path.
6. Use Reload custom CSS after editing a file.

Both paths must be absolute, starting with `/`; `~` and `$XDG_CONFIG_HOME` are
not expanded. SceneDeck refuses a relative path with a warning instead of
resolving it against the directory it was started from.

A custom stylesheet must be a regular UTF-8 file no larger than 1 MiB. The path
must name the file itself: a symbolic link is refused even when it points to a
valid file, and Settings then reports "Too many levels of symbolic links".

It must also be self-contained. SceneDeck rejects the whole file when it finds:

- `@import`, in any spelling, including CSS escapes such as `@\69mport`;
- `url(...)`, quoted or not, also inside another function such as
  `cross-fade()`;
- an `@` that does not start an at-rule or a color name;
- a malformed token, such as a string broken across lines or a stray closing
  bracket, or blocks nested too deeply.

GTK would otherwise open imported files and images synchronously, including
when a widget first maps. Inline the rules; use CSS colors, gradients, and
built-in icon names rather than external images. `@define-color`, references
such as `@scenedeck_accent`, and `@keyframes` are allowed.

If a custom file cannot be read or contains CSS parse errors, SceneDeck keeps the
base and built-in theme providers loaded and reports the problem in Settings and
logs. A malformed custom stylesheet is skipped as a whole. Disable Custom CSS to fall back to the selected built-in theme.

## Resetting a Broken Theme

If Settings is hard to use because of custom CSS, edit:

```text
$XDG_CONFIG_HOME/scenedeck/config.json
```

Set:

```json
"custom_css": {
  "enabled": false,
  "light_path": null,
  "dark_path": null
}
```

Then restart SceneDeck. The Flatpak keeps this file in
`~/.var/app/io.scenedeck.app/config/scenedeck/config.json`, the Snap in
`~/snap/scenedeck/current/.config/scenedeck/config.json`.

## Snap and Flatpak

The Snap and Flatpak builds run in a sandbox that cannot read the rest of your
home folder. Settings still accepts any absolute path, but a file outside the
sandbox fails to load with a read error. Keep custom CSS in a folder the app
owns, and type the full path, because `~` is not expanded:

- Snap: `~/snap/scenedeck/common/themes/`, for example
  `/home/you/snap/scenedeck/common/themes/my-theme-light.css`. The snap is
  strictly confined and has no `home` plug.
- Flatpak: `~/.var/app/io.scenedeck.app/config/scenedeck/themes/`, for example
  `/home/you/.var/app/io.scenedeck.app/config/scenedeck/themes/my-theme-light.css`.
  The Flatpak is granted no host file system access.

Create the folder first, then copy your files into it from outside the app.

## Examples

Starter files live in `examples/themes/`:

- `my-custom-theme.css`: a blue interaction accent and rounder cards.
- `high-contrast-custom.css`: heavier borders, a wider focus ring and a solid
  backing behind image titles.
- `streaming-red.css`: a red tint on the header and sidebar, with a slate
  accent that stays clear of the red Program tally.

Each example passes the checks above and changes only named colors and
geometry, so Program, Preview and focus keep the built-in theme's colors.

For a complete theme, copy an example into separate light and dark files and
adjust colors for each side.

## Scene wall compatibility

The scene wall uses a native overlay so preview images, shading and fully opaque
text remain independent. Existing theme IDs and custom paths are preserved.
The base stylesheet supplies defaults for new semantic colors; existing overlays
can be reloaded without migration or automatic file changes.

For the supported colors, card-layer selectors, focus rules and migration from
`.scene-card > box`, see [Theme CSS Reference](theme-css-reference.md). Prefer
palette changes over replacing card backgrounds or state outlines. Keep Program
and Preview separate from your interaction accent, and preserve the image scrim
in both light and dark modes. The updated examples work with previews on/off.

Motion follows the app preference and the desktop animation setting. Avoid adding
custom animations that override those preferences. A theme reload does not change
OBS state or discard loaded previews.
