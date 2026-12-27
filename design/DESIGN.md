# Lamma Faraway — design rules

The canvas is the picture; this is the rulebook. Values live in `src/tokens.rs`.

## Colour

| Token | Hex | Job |
|---|---|---|
| Night | #0E0D12 | app ground |
| Night 2 | #16131C | raised surfaces on solid screens |
| Smoke | #24212B | panels, inputs, chips |
| Line | #34303C | borders |
| Wool | #F2EBDD | text and icons |
| Text 2 | #CFC8D8 | secondary text |
| Text 3 | #9C96AB | timestamps, hints |
| Amber | #FFB547 | play, primary action, focus, selection |
| Teal | #2EE6C5 | sync, in sync |
| Rose | #FF5C8A | reactions |

Each accent has one job. No other colours in the interface; the six badge colours belong to
people, not to the UI.

## Glass

* Only over the film. On solid screens (lobby ground, settings, history) use Night 2 / Smoke.
* Two tints, both measured over a pure white frame: icon glass (alpha 128) gives Wool icons
  3.06:1; text glass (alpha 160) gives Wool text 4.74:1. Never lighter.
* Blur is a ¼-size dual-Kawase copy of the film, +70 % saturation, refreshed every frame.
* Hairline 1 pt white 16 %, a 1 pt top highlight, a soft drop shadow only on floating panels.
  No coloured glows.

## Type

IBM Plex Sans 12 / 13 / 15 / 20 / 28 / 44; Medium for buttons and names, SemiBold for titles.
IBM Plex Mono only for data: time codes, ping, drift, sizes. Sentence case everywhere; no
all-caps labels, no tracked eyebrow text above headings.

## Shape and space

Radii 8 / 12 / 14 (44 pt buttons) / 18 (play) / 20 (dock) / 26 (panels) / pill.
Spacing on a 4 pt rhythm: 4 8 12 16 24 32 48. The dock sits 18 pt from the window edge.

## Characters

* Identity = character + colour badge + profile face. In a room nobody shares all three; with
  "one character per person" (default) nobody shares a character. Earliest pick keeps it.
* 8 profile faces for your picture; 12 reactions only in the tray and over the film.
* The 3D art from 36 pt up; the flat set drawn to match it below (seats, chat lines, the who-pressed face).

## Controls

* Dock: play 52 pt amber, the rest 44 pt glass. Sync next to play. Ping and drift live in the
  room pill.
* Auto-hide after 2.5 s still; never while paused, hovered, focused, typing, with a menu or the
  tray open, or in the lobby. The cursor hides with them over the film.
* A friend's press: their face on that button for 3 s plus a toast. Newest replaces; your own
  presses show nothing.
* Every control: hover, press, focus ring (2 pt amber, 2 pt out), disabled at 45 %, a name for
  screen readers, a tooltip with its key.

## Motion

* 120 ms hover/press, 180 ms fades, 260 ms panels, 420 ms sparkle → chat morph, 1.6 s reaction
  rise. Ease-out (cubic / expo); a small overshoot only for pops.
* Reduced motion (system or Settings): no movement, short fades only.

## Feedback

* Info 4 s, success 3 s, at most 3 toasts, errors first.
* Errors stay until fixed or dismissed, and say what to do ("Lost the room. Reconnecting…").

## Keys

Space play/pause · ←/→ 10 s · M mute · S sync · C chat · R reactions · 1–6 / Shift 1–6 react ·
F full screen · I file info · Esc close · ? this list. Matched by key position, so AZERTY works.

## Never

Emoji or text glyphs as icons, gradient text, glow halos, all-caps tracked labels, monospace as
decoration, glass on solid screens, an accent used for decoration, a toast as the only report
of an error.
