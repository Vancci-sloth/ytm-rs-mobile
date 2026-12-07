// A check of the pipeline: search through the Rust core and play through its player
// (the desktop's own queue and playback logic). The real interface, screen by screen as
// the desktop app's, replaces this.
import { useEffect, useState } from 'react';
import { AppState, FlatList, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { StatusBar } from 'expo-status-bar';
import YtmCore, { type CoreEvent } from './modules/ytm-core';

type Track = { id: string; title: string; artists: { name: string }[]; duration?: number };
type PlayerState = {
  queue: Track[];
  index: number | null;
  playing: boolean;
  buffering: boolean;
  shuffled: boolean;
  repeat: 'off' | 'all' | 'one';
};

const player = (cmd: object) => YtmCore.player(JSON.stringify(cmd));

export default function App() {
  const [query, setQuery] = useState('');
  const [tracks, setTracks] = useState<Track[]>([]);
  const [state, setState] = useState<PlayerState | null>(null);
  const [status, setStatus] = useState('');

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
    YtmCore.start('');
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

  return (
    <View style={styles.page}>
      <StatusBar style="light" />
      <TextInput
        style={styles.search}
        placeholder={YtmCore.tr('nav-search-music')}
        placeholderTextColor="#888"
        value={query}
        onChangeText={setQuery}
        onSubmitEditing={search}
        returnKeyType="search"
      />
      <Pressable onPress={search}>
        <Text style={styles.button}>Search</Text>
      </Pressable>
      <Text style={styles.status}>{status}</Text>
      <FlatList
        data={tracks}
        keyExtractor={(t) => t.id}
        renderItem={({ item, index }) => (
          <Pressable style={styles.row} onPress={() => player({ type: 'PlayList', tracks, start: index })}>
            <Text style={styles.title}>{item.title}</Text>
            <Text style={styles.artist}>{item.artists.map((a) => a.name).join(', ')}</Text>
          </Pressable>
        )}
      />
      <Text style={styles.status}>
        {current
          ? `${current.title} · ${(state?.index ?? 0) + 1}/${state?.queue.length}${state?.buffering ? ' · …' : ''}${state?.shuffled ? ' · shuffle' : ''} · repeat ${state?.repeat}`
          : ''}
      </Text>
      <View style={styles.controls}>
        <Pressable onPress={() => player({ type: 'Prev' })}>
          <Text style={styles.button}>Prev</Text>
        </Pressable>
        <Pressable onPress={() => player({ type: 'Toggle' })}>
          <Text style={styles.button}>{state?.playing ? 'Pause' : 'Play'}</Text>
        </Pressable>
        <Pressable onPress={() => player({ type: 'Next' })}>
          <Text style={styles.button}>Next</Text>
        </Pressable>
        <Pressable onPress={() => player({ type: 'ToggleShuffle' })}>
          <Text style={styles.button}>Shuffle</Text>
        </Pressable>
        <Pressable onPress={() => player({ type: 'Repeat' })}>
          <Text style={styles.button}>Repeat</Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: '#0f0f0f', paddingTop: 48 },
  search: { margin: 12, padding: 12, borderRadius: 8, backgroundColor: '#212121', color: '#fff' },
  status: { color: '#aaa', marginHorizontal: 12 },
  row: { paddingHorizontal: 12, paddingVertical: 10 },
  title: { color: '#fff', fontSize: 16 },
  artist: { color: '#aaa' },
  controls: { flexDirection: 'row', justifyContent: 'space-around', padding: 16 },
  button: { color: '#fff', fontSize: 18 },
});
