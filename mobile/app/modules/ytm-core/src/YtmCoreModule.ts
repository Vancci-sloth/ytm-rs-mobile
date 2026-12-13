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

/** What the system's bars and a cutout cover of the window, in dp. */
export type Insets = { top: number; bottom: number; left: number; right: number };

type Events = {
  onCoreEvent(event: CoreEvent): void;
  /** The insets changed, once `insets()` has been asked. */
  onInsets(insets: Insets): void;
};

declare class YtmCoreModule extends NativeModule<Events> {
  /** Starts the core once; `language` is an interface language (`es-ES`) or '' for the system's. */
  start(language: string): void;
  /** A backend request, shaped like `backend::Req` (see mobile/rust/src/wire.rs). */
  request(json: string): void;
  /** A player command: `{ type: 'PlayList', tracks, start }`, `{ type: 'Next' }`… (mobile/rust/src/play.rs). */
  player(json: string): void;
  /** Now playing's Related panel for the song playing, as JSON: `{ load, text, retry,
   * shelves }`, or null (mobile/rust/src/content/related.rs). */
  related(): string;
  /** The Related panel's Try again. */
  relatedRetry(): void;
  /** Up next's "Playing from …", as JSON `{ label, name, target, liked }` or null
   * (mobile/rust/src/content/queue.rs). */
  playingFrom(): string;
  /** The search box's text changed, or it was focused: its suggestions are asked for. */
  suggest(text: string): void;
  /** The search box's suggestions for `text`, as JSON `{ terms: [{text, bold, forget}],
   * hits: [{card, line}] }` (mobile/rust/src/content/suggest.rs). */
  suggestions(text: string): string;
  /** Recognize song: `{ type: 'Toggle' | 'Close' | 'Play' | 'Playlist' | 'Denied' }`. Its
   * card comes as the player's `{ type: 'Recognize', card }` (mobile/rust/src/recognizing.rs). */
  recognize(json: string): void;
  /** What Recognize song hears now, 0 to 1 from low to high. */
  recognizeBars(): number[];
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
  /** A shape the core draws ("spotify", the logo's arcs), `px` square in white, as a
   * `data:` URI to tint. */
  shapePng(kind: string, px: number, density: number): string | null;
  /** Song ratings, as JSON: of `rows` (the songs on show, which are asked about) and of
   * the song heard, with Settings › Song ratings' switches (mobile/rust/src/content.rs). */
  ratings(rows: string[]): string;
  /** A sideways ScrollView (its node) of `count` items `step` points apart goes one a
   * swipe, riding there from the finger's speed and slowing all the way; a step of 0 lets
   * it coast again. */
  snapScroll(node: number, step: number, count: number): Promise<void>;
  /** A theme's cover, as a `data:` URI, or null. */
  themeCover(id: string): string | null;
  /** Reads the phone's accent again (it follows the wallpaper). */
  readSystemAccent(): void;
  /** The app's frame, as JSON: `{ page, canGoBack, settingsOpen, settingsTab, settingsTitle, npOpen, npTab, timeLeft, visits, refreshes }`
   * (mobile/rust/src/shell.rs). */
  shell(): string;
  /** Tell the frame something: `{ type: 'Go', page }`, `{ type: 'Back' }`, `{ type: 'OpenNowPlaying', open }`,
   * `{ type: 'PickNpTab', tab }`, `{ type: 'ToggleTimeLeft' }`, `{ type: 'SettingsTab', tab, open }`. Whether it did something (Back with nowhere to go doesn't). */
  shellCommand(json: string): boolean;
  /** What a page shows now, as JSON `{ state, data, revision }` (mobile/rust/src/content.rs). */
  content(page: string): string;
  /** Something tapped on a page, shaped like the desktop's `ui::Action`; answers `{ copy }`. */
  contentAct(json: string): string;
  /** The account, as JSON: `{ signedIn, signingIn, name, avatar, revision }`. */
  account(): string;
  /** The dialog open over the pages, as JSON: null, `{ kind: 'PickPlaylist', rows, empty }` with
   * the playlists `query` finds, `{ kind: 'NewPlaylist' }` or `{ kind: 'Confirm', title, body, ok, name, act }`. */
  dialog(query: string): string;
  /** A song's (`{ track, album }`) or a card's (`{ card }`) menu, as JSON rows. */
  menu(json: string): string;
  /** Settings, as JSON (mobile/rust/src/settings.rs): the categories (`tab` null), a
   * category's sections and rows, or what `query` finds in all of them. */
  settingsView(tab: string | null, query: string): string;
  /** A row's control changed: its `key` and new value as JSON; answers `{ copy, toast, restart }`. */
  settingsSet(key: string, value: string): string;
  /** Switches the launcher's icon to alias `id` of `ids` (Settings › App icon). */
  setAppIcon(id: string, ids: string[]): void;
  /** The music video's full screen: the system's bars hidden, and a `wide` video with the phone on its side. */
  videoFullScreen(on: boolean, wide: boolean): void;
  /** Picture in picture, `width`×`height` in shape; false where the phone has none. */
  pictureInPicture(width: number, height: number): boolean;
  /** Whether the app is in picture in picture now. */
  inPictureInPicture(): boolean;
  /** "Play on" (mobile/rust/src/play_on.rs), as JSON; `opened`, it's just been opened. */
  playOn(opened: boolean): string;
  /** Now playing's Comments panel for the song playing, as JSON, or null (mobile/rust/src/comments_view.rs). */
  comments(): string;
  /** Something tapped or typed on the Comments panel, as JSON (`{ type: 'Toggle', id, token }`…). */
  commentsAct(json: string): void;
  /** Now playing's lyrics options and Search lyrics, as JSON (mobile/rust/src/play/lyrics.rs). */
  lyricsView(): string;
  /** Something tapped or typed on the lyrics options or Search lyrics, as JSON (`{ type: 'Source', key }`…). */
  lyricsAct(json: string): void;
  /** The Spotify transfer's page, as JSON (mobile/rust/src/transfer_view.rs). */
  transfer(): string;
  /** Something tapped or typed on the transfer's page, as JSON; `{copy}` comes back. */
  transferAct(json: string): string;
  /** The card that follows the transfer above the player, as JSON, or null. */
  transferCard(): string;
  /** The banner over the search page while a transfer's match is chosen there, as JSON, or null. */
  transferPick(): string;
  /** A song tapped on the search page while choosing a match, as JSON. */
  transferUsePick(json: string): void;
  /** How far up from the bottom Now playing's content ends, in points (the player bar's over the rest). */
  setNpBottom(points: number): void;
  /** Keeps the screen on, or lets it go off again. */
  keepScreenOn(on: boolean): void;
  /** Starts the app again (Settings' Restart to apply). */
  restart(): void;
  /** Puts text on the clipboard. */
  copy(text: string): void;
  /** Asks where to save `text` with Android's own save dialog, `suggestedName` filled in:
   * true once written, false if backed out of; rejects when it couldn't be written. */
  saveTextDocument(suggestedName: string, mimeType: string, text: string): Promise<boolean>;
  /** Where the song is, as JSON: `{ pos, total, playing, buffering }`, seconds. */
  position(): string;
  /** A cover from a list's thumbnails (JSON) to draw `px` physical pixels wide, as JSON:
   * `{ url, uv: [x0, y0, x1, y1], big }`, or null without one. */
  coverImage(thumbs: string, px: number): string | null;
  /** What the system's bars and a cutout cover of the window, in dp; asked, it also
   * says `onInsets` when they change. */
  insets(): Insets;
}

export default requireNativeModule<YtmCoreModule>('YtmCore');
