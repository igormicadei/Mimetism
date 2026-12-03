# Recipes and gestures

## Recipe fields and actions

Set seed to an unsigned 64-bit integer and actions to an ordered list of 1 to 256 steps. The layout field contains the display snapshot for coordinate-based plans. Set mouse_start to the starting point for mouse movement toward a target. Insert wait between steps when the receiving app needs time to update.

| Action | Fields and behavior |
| --- | --- |
| wait | ms adds a pause in milliseconds. |
| mouse_move | target is a rectangle. The planner varies the approach based on distance and size. |
| click | target with optional button (left by default), count (1 or 2), hold_ms, and follow. Follow modes are off, settle for a short drift, or park with a target rectangle. |
| mouse_drag / mouse_button | Drag uses from and to rectangles and an optional button. A separate button action uses button and down. |
| scroll | Nonzero signed delta per pulse. Optional target, horizontal, and pulses (1 to 32). Standard Windows wheel increments are 120 units. |
| key_tap / key_press | Supply key and optional hold_ms for a tap, or key and down for a separate press or release. |
| chord | Two to eight physical scan keys in keys, with optional hold_ms. Keys release in reverse order. |
| type_text | text with optional mistakes, correction, keyboard_layout, mistake_characters and language. |
| touch_tap | point, optional count (1 or 2), and optional hold_ms. |
| touch_stroke | from and to points, duration_ms, and optional flick. |
| two_finger | center, span_px, duration_ms and optional translation, scale and degrees. Scale below 1 pinches, above 1 spreads. Positive degrees rotate clockwise in screen coordinates. |

Use signed physical desktop pixels. Rectangle right and bottom edges are exclusive. Touch contacts within one gesture must remain on one display. To combine input devices, order the actions explicitly. For example, click a known field, wait for focus, then type text.

## Control typing mistakes

| Setting | Behavior |
| --- | --- |
| mistakes: false | Exact text with variable timing, even when correction is present. |
| mistakes: true | Seeded slips and repairs. An explicit correction takes precedence over automatic mistakes. |
| mistakes omitted | Exact text by default. A supplied correction is still used. |
| keyboard_layout | us (default), abnt2, or legacy French azerty. The planner uses nearby keys and Shift relations, for example = in place of +. |
| mistake_characters | any (default), letters, or numbers. Numbers limits the mistake to ASCII digits. The filter also checks scripted wrong characters. |
| language | en, pt-BR, or fr enables a small built-in close-word list. Omit to use key slips and omissions alone. |

Automatic mistakes include adjacent-key substitution or overlapping presses, missed or extra Shift, omitted characters, and close-word substitution when enabled. The planner may continue typing before pausing and backspacing. Added repair pauses are 140–380 ms for key slips, 260–650 ms for omissions, and 380–900 ms for word substitutions. Short text can finish without any slip for the chosen seed.

Try seeded slips in an ASCII-digit field

```json
{
  "seed": 7,
  "actions": [
    {
      "action": "type_text",
      "text": "734900182674509123",
      "mistakes": true,
      "keyboard_layout": "abnt2",
      "mistake_characters": "numbers"
    }
  ]
}
```

Example of a scripted correction

```json
{
  "after_chars": 4,
  "wrong_ascii": "zx",
  "pause_ms": 350
}
```

after_chars counts Unicode code points in the intended text. wrong_ascii accepts 1 to 12 printable ASCII characters without spaces. The planner inserts them, waits, erases them with Backspace, and resumes. Use a field that accepts Unicode input and Backspace to observe the final intended text.

## Sources

- src/planner.rs
- src/planner/typing.rs
- src/timeline.rs
- tests/timeline.rs

