import { NativeModule, requireNativeModule } from 'expo';

/**
 * What the Rust core says: a backend answer, an audio event, the player (how it stands,
 * or what it asks of the app; see mobile/rust/src/play.rs), or a request of the app.
 */
export type CoreEvent =
  | { kind: 'response'; json: string }
  | { kind: 'audio'; json: string }
  | { kind: 'player'; json: string }
  | { kind: 'content'; revision: number }
  | { kind: 'openUrl'; url: string }
  | { kind: 'turnstileNeeded' };

type Events = {
  onCoreEvent(event: CoreEvent): void;
};

declare class YtmCoreModule extends NativeModule<Events> {
  /** Starts the core once; `language` is an interface language (`es-ES`) or '' for the system's. */
  start(language: string): void;
  /** A backend request, shaped like `backend::Req` (see mobile/rust/src/wire.rs). */
  request(json: string): void;
  /** A player command: `{ type: 'PlayList', tracks, start }`, `{ type: 'Next' }`… (mobile/rust/src/play.rs). */
  player(json: string): void;
  /** Saves the player's session now, before Android may end the app in the background. */
  savePlayer(): void;
  /** An audio engine command, shaped like `audio::AudioCmd`. */
  audio(json: string): void;
  /** An interface string by its id in locales/ (the desktop's `tr!`). */
  tr(id: string): string;
  turnstileToken(token: string | null, error: string | null): void;
  /** The look to draw with, as JSON: the theme and Settings › Appearance resolved by the
   * desktop's theme.rs (mobile/rust/src/look.rs). */
  look(): string;
  /** Change Settings › Appearance: `{ theme }`, `{ mode }`, `{ accent }`, `{ font }`, `{ animSpeed }`. */
  setLook(json: string): void;
  /** The themes, as JSON: `[{ id, name, creators, blurb, source, hasCover }]`. */
  themeList(): string;
  /** A theme's cover, as a `data:` URI, or null. */
  themeCover(id: string): string | null;
  /** Reads the phone's accent again (it follows the wallpaper). */
  readSystemAccent(): void;
  /** The app's frame, as JSON: `{ page, canGoBack, settingsOpen, npOpen, npTab, timeLeft, visits, refreshes }`
   * (mobile/rust/src/shell.rs). */
  shell(): string;
  /** Tell the frame something: `{ type: 'Go', page }`, `{ type: 'Back' }`, `{ type: 'OpenNowPlaying', open }`,
   * `{ type: 'PickNpTab', tab }`, `{ type: 'ToggleTimeLeft' }`. Whether it did something (Back with nowhere to go doesn't). */
  shellCommand(json: string): boolean;
  /** What a page shows now, as JSON `{ state, data, revision }` (mobile/rust/src/content.rs). */
  content(page: string): string;
  /** Something tapped on a page, shaped like the desktop's `ui::Action`; answers `{ copy }`. */
  contentAct(json: string): string;
  /** The account, as JSON: `{ signedIn, signingIn, name, avatar, revision }`. */
  account(): string;
  /** The dialog open over the pages, as JSON: null, or `{ kind, rows, empty }` with the
   * playlists `query` finds. */
  dialog(query: string): string;
  /** A song's (`{ track, album }`) or a card's (`{ card }`) menu, as JSON rows. */
  menu(json: string): string;
  /** Puts text on the clipboard. */
  copy(text: string): void;
  /** Where the song is, as JSON: `{ pos, total, playing, buffering }`, seconds. */
  position(): string;
  /** A cover from a list's thumbnails (JSON) to draw `px` physical pixels wide, as JSON:
   * `{ url, uv: [x0, y0, x1, y1], big }`, or null without one. */
  coverImage(thumbs: string, px: number): string | null;
  /** What the system's bars and a cutout cover of the window, in dp. */
  insets(): { top: number; bottom: number; left: number; right: number };
}

export default requireNativeModule<YtmCoreModule>('YtmCore');
