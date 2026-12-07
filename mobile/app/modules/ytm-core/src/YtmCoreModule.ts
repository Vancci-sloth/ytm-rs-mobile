import { NativeModule, requireNativeModule } from 'expo';

/** What the Rust core says: a backend answer, an audio event, or a request of the app. */
export type CoreEvent =
  | { kind: 'response'; json: string }
  | { kind: 'audio'; json: string }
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
  /** An audio engine command, shaped like `audio::AudioCmd`. */
  audio(json: string): void;
  /** An interface string by its id in locales/ (the desktop's `tr!`). */
  tr(id: string): string;
  turnstileToken(token: string | null, error: string | null): void;
}

export default requireNativeModule<YtmCoreModule>('YtmCore');
