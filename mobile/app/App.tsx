// A check of the pipeline: search through the Rust core, play through its player (the
// desktop's own queue and playback logic), drawn in the desktop's look (its themes,
// resolved by the core). The real interface, screen by screen as the desktop app's,
// replaces this.
import { useEffect, useMemo, useState } from 'react';
import { AppState, FlatList, Image, Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { StatusBar } from 'expo-status-bar';
import YtmCore, { type CoreEvent } from './modules/ytm-core';
import { ThemeProvider, useTheme } from './theme';

// The core first: the look comes from it.
YtmCore.start('');

type Track = { id: string; title: string; artists: { name: string }[]; duration?: number };
type PlayerState = {
  queue: Track[];
  index: number | null;
  playing: boolean;
  buffering: boolean;
  shuffled: boolean;
  repeat: 'off' | 'all' | 'one';
  cover: { accent: string; brightness: number };
};
type ThemeInfo = { id: string; name: string; hasCover: boolean };

const player = (cmd: object) => YtmCore.player(JSON.stringify(cmd));

/** Settings › Appearance › Mode, as the desktop labels it (`theme::Appearance`). */
const MODE_LABEL = { system: 'ui-system', light: 'ui-mode-light', dark: 'ui-mode-dark' } as const;

export default function App() {
  return (
    <ThemeProvider>
      <Check />
    </ThemeProvider>
  );
}

function Check() {
  const t = useTheme();
  const [query, setQuery] = useState('');
  const [tracks, setTracks] = useState<Track[]>([]);
  const [state, setState] = useState<PlayerState | null>(null);
  const [status, setStatus] = useState('');
  const themes = useMemo<ThemeInfo[]>(() => JSON.parse(YtmCore.themeList()), []);

  useEffect(() => {
    const sub = YtmCore.addListener('onCoreEvent', (e: CoreEvent) => {
      if (e.kind === 'response') {
        const r = JSON.parse(e.json);
        if (r.type === 'Search') setTracks(r.tracks);
        else if (r.type === 'Error') setStatus(r.text);
      } else if (e.kind === 'player') {
        const p = JSON.parse(e.json);
        if (p.type === 'State') setState(p);
        else if (p.type === 'Toast') setStatus(p.text);
      }
    });
    // How the player stands, in case it played on while this was away.
    player({ type: 'State' });
    const bg = AppState.addEventListener('change', (s) => s !== 'active' && YtmCore.savePlayer());
    return () => {
      sub.remove();
      bg.remove();
    };
  }, []);

  const search = () => {
    setStatus('');
    YtmCore.request(JSON.stringify({ type: 'Search', query }));
  };

  const current = state?.index != null ? state.queue[state.index] : undefined;
  const c = t.color;
  const chip = (on: boolean) => ({
    backgroundColor: on ? c.text : t.glass(0.09),
    borderRadius: Math.min(17, Math.max(4, t.tokens.radius.widget * 0.55)),
    paddingHorizontal: 12,
    paddingVertical: 6,
  });
  const chipText = (on: boolean) => [t.font('semibold', 13.5), { color: on ? c.onText : c.text }];
  const mode = t.tokens.choices.mode || 'system';

  return (
    <View style={[styles.page, { backgroundColor: c.page }]}>
      <StatusBar style={t.light ? 'dark' : 'light'} />
      <ScrollView horizontal style={styles.strip} contentContainerStyle={styles.stripIn} showsHorizontalScrollIndicator={false}>
        {themes.map((th) => {
          const on = th.id === t.tokens.id;
          const cover = th.hasCover ? YtmCore.themeCover(th.id) : null;
          return (
            <Pressable key={th.id} onPress={() => t.choose({ theme: th.id })} style={styles.themeCard}>
              {cover ? (
                <Image source={{ uri: cover }} style={[styles.themeCover, { borderRadius: t.tokens.radius.card, borderColor: on ? c.accent : 'transparent' }]} />
              ) : null}
              <Text numberOfLines={1} style={[t.font(on ? 'semibold' : 'regular', 12), { color: on ? c.text : c.textDim }]}>
                {th.name}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>
      <View style={styles.modes}>
        {(['system', 'light', 'dark'] as const).map((m) => (
          <Pressable key={m} style={chip(mode === m)} onPress={() => t.choose({ mode: m })}>
            <Text style={chipText(mode === m)}>{YtmCore.tr(MODE_LABEL[m])}</Text>
          </Pressable>
        ))}
      </View>
      <TextInput
        style={[
          styles.search,
          t.font('regular', 14),
          { backgroundColor: t.glass(0.08), color: c.text, borderRadius: t.tokens.preset.app.search_radius ?? t.tokens.radius.widget },
        ]}
        placeholder={YtmCore.tr('nav-search-music')}
        placeholderTextColor={c.textFaint}
        selectionColor={c.accent}
        value={query}
        onChangeText={setQuery}
        onSubmitEditing={search}
        returnKeyType="search"
      />
      {status ? <Text style={[t.font('regular', 12.5), styles.status, { color: c.textDim }]}>{status}</Text> : null}
      <FlatList
        data={tracks}
        keyExtractor={(tr) => tr.id}
        renderItem={({ item, index }) => {
          const playing = current?.id === item.id;
          return (
            <Pressable
              style={({ pressed }) => [styles.row, { borderRadius: 8, backgroundColor: pressed || playing ? t.glass(0.07) : 'transparent' }]}
              onPress={() => player({ type: 'PlayList', tracks, start: index })}
            >
              <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: playing ? c.accent : c.text }]}>
                {item.title}
              </Text>
              <Text numberOfLines={1} style={[t.font('regular', 13), { color: c.textDim }]}>
                {item.artists.map((a) => a.name).join(', ')}
              </Text>
            </Pressable>
          );
        }}
      />
      <View style={[styles.bar, { backgroundColor: t.panel(0.35), borderRadius: t.tokens.radius.panel }]}>
        <Text numberOfLines={1} style={[t.font('semibold', 15), { color: c.text }]}>
          {current ? current.title : ' '}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 13.5), { color: c.textDim }]}>
          {current
            ? `${(state?.index ?? 0) + 1}/${state?.queue.length}${state?.buffering ? ' · …' : ''}${state?.shuffled ? ' · shuffle' : ''} · repeat ${state?.repeat}`
            : ' '}
        </Text>
        <View style={styles.controls}>
          <Pressable style={chip(false)} onPress={() => player({ type: 'Prev' })}>
            <Text style={[styles.icon, { color: c.text }]}>{'\u{e15f}'}</Text>
          </Pressable>
          <Pressable style={[chip(false), { backgroundColor: c.accent }]} onPress={() => player({ type: 'Toggle' })}>
            <Text style={[styles.icon, { color: c.onAccent }]}>{state?.playing ? '\u{e12e}' : '\u{e13c}'}</Text>
          </Pressable>
          <Pressable style={chip(false)} onPress={() => player({ type: 'Next' })}>
            <Text style={[styles.icon, { color: c.text }]}>{'\u{e160}'}</Text>
          </Pressable>
          <Pressable style={chip(!!state?.shuffled)} onPress={() => player({ type: 'ToggleShuffle' })}>
            <Text style={[styles.icon, { color: state?.shuffled ? c.onText : c.text }]}>{'\u{e15e}'}</Text>
          </Pressable>
          <Pressable style={chip(state?.repeat !== 'off' && !!state)} onPress={() => player({ type: 'Repeat' })}>
            <Text style={[styles.icon, { color: state && state.repeat !== 'off' ? c.onText : c.text }]}>
              {state?.repeat === 'one' ? '\u{e1fd}' : '\u{e146}'}
            </Text>
          </Pressable>
        </View>
        <Text style={[t.font('regular', 11), { color: c.textFaint }]}>
          {`${t.tokens.font.ui.faces[0]} · accent ${c.accent} · cover ${state?.cover?.accent ?? '-'} · glass ${t.tokens.glass}`}
        </Text>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, paddingTop: 40 },
  strip: { flexGrow: 0 },
  stripIn: { paddingHorizontal: 12, gap: 10 },
  themeCard: { width: 76, gap: 4 },
  themeCover: { width: 76, height: 76, borderWidth: 2 },
  modes: { flexDirection: 'row', gap: 8, paddingHorizontal: 12, paddingTop: 10 },
  search: { margin: 12, paddingHorizontal: 16, paddingVertical: 10 },
  status: { marginHorizontal: 12 },
  row: { paddingHorizontal: 12, paddingVertical: 8, marginHorizontal: 4 },
  bar: { margin: 8, padding: 12, gap: 2 },
  controls: { flexDirection: 'row', justifyContent: 'space-around', paddingVertical: 10 },
  icon: { fontFamily: 'lucide', fontSize: 20, lineHeight: 20, includeFontPadding: false },
});
