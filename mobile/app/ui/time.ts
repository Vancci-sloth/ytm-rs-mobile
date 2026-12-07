// Times as the desktop writes them (`player::fmt_time`, `ui::fmt_end`, `ui::fmt_running`).

/** `player::fmt_time`: whole seconds as "m:ss". */
export const fmtTime = (secs: number) => {
  const s = Math.max(0, Math.trunc(secs));
  return `${Math.trunc(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};

/** A stream's length in whole seconds, rounded as the song's listed length is
 * (`ui::whole_length`): cut short, 369.6 s would read 6:09 beside the 6:10 in its row. */
const wholeLength = (total: number) => Math.round(total);

/** The time still to go with `left`: whole seconds of both, so the time so far and the
 * time left add up to the length; at the end it's none (`ui::fmt_left`). */
function fmtLeft(pos: number, total: number, left: boolean): string | null {
  if (!(left && total > 0)) return null;
  return '-' + fmtTime(pos >= total ? 0 : Math.max(0, wholeLength(total) - Math.max(0, Math.trunc(pos))));
}

/** The right end of a time split along a seek bar: the length, or with `left` the time still to go. */
export const fmtEnd = (pos: number, total: number, left: boolean) => fmtLeft(pos, total, left) ?? fmtTime(wholeLength(total));

/** A running time as one label: "0:36 / 1:27", or with `left` "-0:51 / 1:27". */
export const fmtRunning = (pos: number, total: number, left: boolean) =>
  `${fmtLeft(pos, total, left) ?? fmtTime(pos)} / ${fmtTime(wholeLength(total))}`;
