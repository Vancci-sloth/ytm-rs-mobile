// Now playing's lyrics options (`nowplaying::lyric_options`: the source, translation,
// romanization and this song's timing) and Search lyrics (`dialogs::ManualLyrics`: the
// lyrics services searched by hand, a file imported, or back to the automatic lyrics), as a
// phone has them: the options as a sheet up from the foot, the search as a page over the
// screen. What they show and do is the core's (mobile/rust/src/play/lyrics.rs).
import { useEffect, useState, useSyncExternalStore } from 'react';
import { ActivityIndicator, Animated, AppState, BackHandler, Pressable, ScrollView, Text, View } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import { onPlayerEvent, share, tr, useInsets } from '../core';
import YtmCore from '../modules/ytm-core';
import { ForceDark, useTheme } from '../theme';
import { IconButton, Pill } from './controls';
import { Field } from './Dialogs';
import { I, Icon, M, MIcon } from './icon';
import { Toggle } from './settingControls';
import { BottomSheet, useKeyboard } from './Sheet';

type Source = { key: string; name: string; sync: string; syncLabel: string };
type Found = { name: string; sync: string; meta: string; preview: string[] };
type Search = {
  /** Counts the times it was opened: the fields start over from the song's for each. */
  opened: number;
  title: string;
  artist: string;
  album: string;
  duration: string;
  searching: boolean;
  importing: boolean;
  importError: string | null;
  error: string | null;
  empty: boolean;
  results: Found[] | null;
};
type LyricsView = {
  id: string | null;
  loaded: boolean;
  custom: boolean;
  shown: Source | null;
  sources: Source[];
  trans: boolean;
  transLabel: string;
  roman: boolean;
  timing: { label: string; zero: boolean } | null;
  search: Search | null;
};

let view: LyricsView | null = null;
let fresh = false;
const subs = new Set<() => void>();
let listening = false;
function read(): LyricsView {
  if (!fresh || !view) {
    view = share(view, JSON.parse(YtmCore.lyricsView()) as LyricsView);
    fresh = true;
  }
  return view;
}
function subscribe(f: () => void) {
  subs.add(f);
  if (!listening) {
    listening = true;
    // The lyrics changed, or what's playing, or Settings › Lyrics.
    onPlayerEvent((p) => {
      if (p.type !== 'Lyrics' && p.type !== 'State' && p.type !== 'Settings') return;
      fresh = false;
      subs.forEach((g) => g());
    });
  }
  return () => {
    subs.delete(f);
  };
}
const useLyrics = () => useSyncExternalStore(subscribe, read);
const lyricsAct = (a: object) => YtmCore.lyricsAct(JSON.stringify(a));

let optionsOpen = false;
const optionSubs = new Set<() => void>();
const setOptions = (on: boolean) => {
  if (on === optionsOpen) return;
  optionsOpen = on;
  optionSubs.forEach((f) => f());
};
const subscribeOptions = (f: () => void) => {
  optionSubs.add(f);
  return () => {
    optionSubs.delete(f);
  };
};

/** The lyrics options' button, over the lyrics' top right corner as the video's are over
 * its corners. */
export function LyricsOptionsButton() {
  const t = useTheme();
  const label = tr('ui-options');
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={() => setOptions(true)}
      hitSlop={6}
      style={({ pressed }) => ({ position: 'absolute', top: 4, right: 4, width: 36, height: 36, borderRadius: 18, alignItems: 'center', justifyContent: 'center', backgroundColor: t.shade(pressed ? 0.7 : 0.45) })}
    >
      <Icon glyph={I.SLIDERS_HORIZONTAL} size={17} color="#ffffff" />
    </Pressable>
  );
}

/** The lyrics options and Search lyrics, when they're open; and the app going to the
 * background, where no lyrics are on screen (none are asked for until it's back). */
export function LyricsLayer() {
  const v = useLyrics();
  const options = useSyncExternalStore(subscribeOptions, () => optionsOpen);
  useEffect(() => {
    lyricsAct({ type: 'AppShown', shown: AppState.currentState === 'active' });
    const sub = AppState.addEventListener('change', (s) => lyricsAct({ type: 'AppShown', shown: s === 'active' }));
    return () => sub.remove();
  }, []);
  return (
    <>
      {options ? <Options v={v} /> : null}
      {v.search ? (
        // A page over Now playing, dark as it is.
        <ForceDark>
          <SearchPage key={v.search.opened} s={v.search} />
        </ForceDark>
      ) : null}
    </>
  );
}

/** A line of small grey text over a part of the sheet. */
function Caption({ text }: { text: string }) {
  const t = useTheme();
  return (
    <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, paddingHorizontal: 16, paddingTop: 12, paddingBottom: 4 }]}>
      {text}
    </Text>
  );
}

/** A label with its switch; the whole row switches it (`switch_row`). */
function SwitchRow({ label, on, onChange }: { label: string; on: boolean; onChange(on: boolean): void }) {
  const t = useTheme();
  return (
    <Pressable onPress={() => onChange(!on)} style={({ pressed }) => ({ minHeight: 56, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
      <Text numberOfLines={2} style={[t.font('regular', 16), { color: t.color.text, flex: 1, marginRight: 12 }]}>
        {label}
      </Text>
      <Toggle on={on} label={label} onChange={onChange} />
    </Pressable>
  );
}

/** What a row does, as a menu's rows (Search lyrics…, Reset to automatic lyrics). */
function ActionRow({ glyph, label, onPress }: { glyph: string; label: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="menuitem" accessibilityLabel={label} onPress={onPress} style={({ pressed }) => ({ height: 48, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
      <View style={{ width: 24, alignItems: 'center' }}>
        <Icon glyph={glyph} size={22} />
      </View>
      <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text, marginLeft: 24, flex: 1 }]}>
        {label}
      </Text>
    </Pressable>
  );
}

/** The sheet: the sources that have the song's lyrics (the one shown ticked), Translation
 * and Romanization, this song's timing for the source shown, then Search lyrics… and, for
 * lyrics picked or imported, Reset to automatic lyrics. */
function Options({ v }: { v: LyricsView }) {
  const t = useTheme();
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      setOptions(false);
      return true;
    });
    return () => sub.remove();
  }, []);
  const shown = v.shown;
  // Lyrics picked from a source that's off show too, and are listed with the rest.
  const sources = shown && !v.sources.some((s) => s.key === shown.key) ? [shown, ...v.sources] : v.sources;
  return (
    <BottomSheet title={tr('settings-lyrics')} floating onClose={() => setOptions(false)}>
      {(leave) => (
        <ScrollView bounces={false} overScrollMode="never">
          {shown ? (
            <>
              <Caption text={tr(sources.length > 1 ? 'player-lyrics-source' : 'player-only-lyrics-source')} />
              {sources.map((s) => {
                const on = s.key === shown.key;
                return (
                  <Pressable
                    key={s.key}
                    accessibilityRole="radio"
                    accessibilityLabel={s.name}
                    accessibilityState={{ checked: on }}
                    onPress={() => !on && lyricsAct({ type: 'Source', key: s.key })}
                    style={({ pressed }) => ({ height: 56, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
                  >
                    <View style={{ flex: 1 }}>
                      <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text }]}>
                        {s.name}
                      </Text>
                      <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim }]}>
                        {s.syncLabel}
                      </Text>
                    </View>
                    {on ? <Icon glyph={I.CHECK} size={20} /> : null}
                  </Pressable>
                );
              })}
              <View style={{ height: 1, marginVertical: 4, backgroundColor: t.glass(0.2) }} />
            </>
          ) : null}
          <SwitchRow label={v.transLabel} on={v.trans} onChange={(on) => lyricsAct({ type: 'Translation', on })} />
          <SwitchRow label={tr('settings-romanization')} on={v.roman} onChange={(on) => lyricsAct({ type: 'Romanization', on })} />
          {v.timing ? (
            // This song's timing for the source shown: ‹ +0.1s ›, and back to none.
            <View style={{ height: 56, flexDirection: 'row', alignItems: 'center', paddingLeft: 16, paddingRight: 10 }}>
              <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text, flex: 1 }]}>
                {tr('player-timing')}
              </Text>
              {v.timing.zero ? null : <IconButton glyph={I.ROTATE_CW} size={16} label={tr('extra-reset')} onPress={() => lyricsAct({ type: 'Timing', by: 0 })} />}
              <IconButton glyph={I.CHEVRON_LEFT} size={18} label={tr('player-lyrics-earlier')} onPress={() => lyricsAct({ type: 'Timing', by: -1 })} />
              <Text style={[t.font('semibold', 14), { color: t.color.text, minWidth: 52, textAlign: 'center' }]}>{v.timing.label}</Text>
              <IconButton glyph={I.CHEVRON_RIGHT} size={18} label={tr('player-lyrics-later')} onPress={() => lyricsAct({ type: 'Timing', by: 1 })} />
            </View>
          ) : null}
          <View style={{ height: 1, marginVertical: 4, backgroundColor: t.glass(0.2) }} />
          <ActionRow glyph={I.SEARCH} label={tr('player-search-lyrics')} onPress={() => leave(() => lyricsAct({ type: 'Search' }))} />
          {v.custom ? <ActionRow glyph={I.ROTATE_CW} label={tr('player-reset-lyrics')} onPress={() => leave(() => lyricsAct({ type: 'Reset' }))} /> : null}
        </ScrollView>
      )}
    </BottomSheet>
  );
}

/** A lyrics file from the phone (`.lrc` or plain text), copied for the core to read. */
async function importFile() {
  const r = await getDocumentAsync({ type: '*/*', copyToCacheDirectory: true });
  if (!r.canceled && r.assets.length) lyricsAct({ type: 'Import', uri: r.assets[0].uri });
}

/** Search lyrics: the song's title, artist, album and length to search the lyrics services
 * with (changed as they're wrong), or a file to import; what's found, to pick one from.
 * Back, or its arrow, leaves it; a pick or an import keeps the lyrics for the song. */
function SearchPage({ s }: { s: Search }) {
  const t = useTheme();
  const insets = useInsets();
  const keys = useKeyboard();
  const [title, setTitle] = useState(s.title);
  const [artist, setArtist] = useState(s.artist);
  const [album, setAlbum] = useState(s.album);
  const [duration, setDuration] = useState(s.duration);
  const [rise] = useState(() => new Animated.Value(0));
  useEffect(() => {
    Animated.timing(rise, { toValue: 1, duration: t.dur(0.16), useNativeDriver: true }).start();
  }, [rise, t]);
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      lyricsAct({ type: 'CloseSearch' });
      return true;
    });
    return () => sub.remove();
  }, []);
  const can = !s.searching && title.trim() !== '';
  const find = () => {
    if (can) lyricsAct({ type: 'Find', title, artist, album, duration });
  };
  const note = (text: string) => <Text style={[t.font('regular', 14), { color: t.color.textDim, lineHeight: 20 }]}>{text}</Text>;
  return (
    <Animated.View style={{ position: 'absolute', inset: 0, backgroundColor: t.color.bg, paddingTop: insets.top, opacity: rise, transform: [{ translateY: rise.interpolate({ inputRange: [0, 1], outputRange: [24, 0] }) }] }}>
      <View style={{ height: 48, flexDirection: 'row', alignItems: 'center' }}>
        <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-back')} onPress={() => lyricsAct({ type: 'CloseSearch' })} style={({ pressed }) => ({ width: 56, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.BACK} size={24} />
        </Pressable>
        <Text numberOfLines={1} style={[t.font('regular', 20), { color: t.color.text, marginLeft: 4, flex: 1 }]}>
          {tr('dialog-lyrics-title')}
        </Text>
      </View>
      <ScrollView keyboardShouldPersistTaps="handled" contentContainerStyle={{ paddingHorizontal: 16, paddingTop: 8, paddingBottom: Math.max(insets.bottom, keys) + 24, rowGap: 12 }}>
        <Field label={tr('dialog-lyrics-field-title')} value={title} onChange={setTitle} placeholder={tr('dialog-lyrics-hint-title')} onSubmit={find} />
        <Field label={tr('dialog-lyrics-field-artist')} value={artist} onChange={setArtist} placeholder={tr('dialog-lyrics-hint-artist')} onSubmit={find} />
        <View style={{ flexDirection: 'row', columnGap: 12 }}>
          <View style={{ flex: 1 }}>
            <Field label={tr('dialog-lyrics-field-album')} value={album} onChange={setAlbum} placeholder={tr('dialog-lyrics-hint-album')} onSubmit={find} />
          </View>
          <View style={{ width: 112 }}>
            <Field label={tr('dialog-lyrics-field-duration')} value={duration} onChange={setDuration} placeholder={tr('dialog-lyrics-hint-duration')} onSubmit={find} />
          </View>
        </View>
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'flex-end', gap: 10, marginTop: 4 }}>
          <Pill label={tr('dialog-lyrics-import')} glyph={I.UPLOAD} disabled={s.importing} onPress={() => void importFile()} />
          <Pill label={tr('dialog-lyrics-search')} glyph={I.SEARCH} primary disabled={!can} onPress={find} />
        </View>
        <View style={{ height: 1, marginTop: 4, backgroundColor: t.glass(0.2) }} />
        {s.importError ? note(s.importError) : null}
        {s.searching || s.importing ? (
          <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 10, paddingTop: 8 }}>
            <ActivityIndicator color={t.color.text} />
            {s.searching ? note(tr('dialog-lyrics-searching')) : null}
          </View>
        ) : s.error ? (
          note(s.error)
        ) : s.empty ? (
          note(tr('dialog-lyrics-no-results'))
        ) : (
          s.results?.map((r, i) => <FoundCard key={i} r={r} onPress={() => lyricsAct({ type: 'Pick', index: i })} />)
        )}
      </ScrollView>
    </Animated.View>
  );
}

/** One of the lyrics found (`lyrics_result_row`): who has them, how they're synced and how
 * many lines, and their first two lines. */
function FoundCard({ r, onPress }: { r: Found; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={r.name} onPress={onPress} style={({ pressed }) => ({ borderRadius: t.corner(10), paddingHorizontal: 12, paddingVertical: 10, backgroundColor: t.glass(pressed ? 0.11 : 0.05) })}>
      <View style={{ flexDirection: 'row', alignItems: 'baseline', columnGap: 10 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 15), { color: t.color.text, flexShrink: 1 }]}>
          {r.name}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, flexShrink: 1 }]}>
          {r.meta}
        </Text>
      </View>
      {r.preview.map((line, i) => (
        <Text key={i} numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textFaint, marginTop: i ? 0 : 4 }]}>
          {line}
        </Text>
      ))}
    </Pressable>
  );
}
