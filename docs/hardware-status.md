# Hardware verification status

BlazeStitch is developed without a Brother Skitch (PP1) to hand. A change that
sends commands to a machine is only **verified** once it has been run on a
physical machine. This page lists what has not been.

## What is known about the protocol

The Skitch's Bluetooth LE protocol was reverse-engineered by others (see
[NOTICE](../NOTICE)). [Respira](https://github.com/jhbruhn/respira) documents
the original trial and sewing workflow. Motion requests include the two
trial variants below, `START_SEWING` and `NEEDLE_MODE_INSTRUCTIONS`
(go to a stitch while paused, also used to back up over
a thread break). BlazeStitch sends no jog or free-move command.

`MASK_TRACE` (0x0704, payload `00`) starts the machine's own trial run after the
machine's Accept button is pressed. Respira describes it as a check that "the whole
embroidery area is accessible". In a PP1 test, changing the layout corners
still produced a full-field trace. Select **Whole Hoop** for a physical trial.
**Design Area** only previews the sent design's extent and margin on screen.
It does not request motion or replace the pattern. The ruler origin does
not set the machine's starting position.

## PP1 hoop display

Brother specifies a [maximum embroidery area of 100 by 100 mm](https://www.brother-usa.com/home/sewing-embroidery/skitch).
The [PP1 manual, pp. 15-16](https://scale.coolshop-cdn.com/product-media.coolshop-cdn.com/23S8AN/f22f682-brother-skitch-pp1_en_apr24.pdf#page=17)
describes hooping and camera alignment. It gives no four rim clearances.
The screen uses an illustrative 5 mm gap until measurements are entered.
These measurements only change the rendering. The grid and coordinates refer
to the embroidery field. The plastic, magnets and mounting plate are schematic.

## Standalone outline trial (confirmed on one PP1)

The operator confirmed the bounded trial after switching to 0x0710.
The jump-cut setting and exact physical distances were not recorded.

Only the editor's Outline button requests `0x0710`. It reuses the uploaded
layout's top left, bottom right and centre in signed little-endian pairs
of 0.1 mm units relative to the hoop centre. The
[Skitch PP1 Studio protocol notes](https://github.com/leomargontier/Skitch-PP1-Studio/blob/main/docs/PROTOCOL.md)
associate this variant with jump cutting disabled. BlazeStitch leaves
machine settings untouched. Support with jump cutting enabled is unknown.
The app sends one request with no automatic fallback to `0x0704`.
The regular sewing workflow continues to use `0x0704`.

### Previous standalone behaviour with 0x0704

On 2026-12-16 a PP1 accepted a 29.9 by 8.6 mm rectangle in a 100 mm hoop.
The Bluetooth log confirmed the new pattern ID, a single native trial request,
the wait for Accept and subsequent completion. The operator observed travel
around the entire hoop. The log does not measure the path. This agrees with
[Brother's PP1 trial instructions](https://support.brother.com/g/s/hf/htmldoc/hsm/om/pp1/en/pages/04_1340535.html).
Do not use this shortcut to verify clearance around the design alone.

## Temporary pattern handling

The editor’s Outline panel can connect over BLE and submit a temporary PEN
rectangle encoded as a standard pattern. Its records are sewable, but the
shortcut only requests a trial and blocks sewing of its temporary pattern.
Never start sewing with that temporary pattern loaded. This is separate from the send form.
The rectangle uses the displayed placement, margin and selected 70 or 100 mm hoop.
The only motion request is the native trial. The PP1 may reject this pattern
or move across its full range as described on page 22 of the Brother PP1 manual.
Keep the full field clear. Homing and Accept remain under machine control.
Replacing a loaded pattern needs a separate click and does not restore it.
After completion the app attempts to remove only its own temporary pattern.
No sewing or thread steps follow. Automatic removal was not independently confirmed.

## Unverified on hardware

| Change | What it does | What to test |
|---|---|---|
| Trial run **Whole Hoop** | Sends the layout exactly as ZigZag did | Same behaviour as ZigZag |
| Bluetooth reply matching | A reply is only accepted when it starts with the id of the command asked | Long job, polling: no "no answer in time" from stale replies |
| Bluetooth retries and reconnect | A silent command is asked again (up to three times) after the link is put right; three failed polls in a row trigger a reconnect before the machine is called lost; upload chunks are sent again if the link hiccups | Walk away from the machine and back; switch the machine's Bluetooth off and on during a job |
| Bluetooth log | `skitch-bluetooth.log` in BlazeStitch's settings folder (`%APPDATA%\BlazeStitch`) | Attach it to a bug report |

## What the trial run can and cannot promise

BlazeStitch cannot make the needle go anywhere the machine's firmware does not take it.
The trial run is a machine function: it does not sew, pierce the fabric or use thread.
BlazeStitch never sends a jog or move command and never sends coordinates outside the
frame's field (clamped to 35 mm from the centre for the 70 mm frame, 50 mm for the 100 mm
frame).

## Reporting a result

Please open an issue with the machine's firmware version (shown in the Skitch window's
machine details), what the hoop did, the trial setting used, and the
`skitch-bluetooth.log`. A result moves a row from this page to the CHANGELOG as verified.
