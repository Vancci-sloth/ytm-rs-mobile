// A first check of the pipeline: search through the Rust core and play a song with its
// audio engine. The real interface, screen by screen as the desktop app's, replaces this.
import { useEffect, useRef, useState } from 'react';
import { FlatList, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { StatusBar } from 'expo-status-bar';
import YtmCore, { type CoreEvent } from './modules/ytm-core';

type Track = { id: string; title: string; artists: { name: string }[]; duration?: number };

export default function App() {
  const [query, setQuery] = useState('');
  const [tracks, setTracks] = useState<Track[]>([]);
  const [status, setStatus] = useState('');
  const generation = useRef(0);

  useEffect(() => {
    const sub = YtmCore.addListener('onCoreEvent', (e: CoreEvent) => {
      console.log('core event', e.kind);
      if (e.kind === 'response') {
        const r = JSON.parse(e.json);
        if (r.type === 'Search') setTracks(r.tracks);
        else if (r.type === 'Error' || r.type === 'PlayError') setStatus(r.text ?? r.msg);
      } else if (e.kind === 'audio') {
        setStatus(e.json);
      }
    });
    YtmCore.start('');
    return () => sub.remove();
  }, []);

  const search = () => {
    setStatus('');
    console.log('search', query);
    YtmCore.request(JSON.stringify({ type: 'Search', query }));
  };

  const play = (t: Track) => {
    generation.current += 1;
    setStatus(`${t.title}…`);
    YtmCore.request(JSON.stringify({ type: 'Play', videoId: t.id, generation: generation.current, atMs: 0, report: false }));
  };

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
        renderItem={({ item }) => (
          <Pressable style={styles.row} onPress={() => play(item)}>
            <Text style={styles.title}>{item.title}</Text>
            <Text style={styles.artist}>{item.artists.map((a) => a.name).join(', ')}</Text>
          </Pressable>
        )}
      />
      <View style={styles.controls}>
        <Pressable onPress={() => YtmCore.audio(JSON.stringify({ type: 'Pause' }))}>
          <Text style={styles.button}>Pause</Text>
        </Pressable>
        <Pressable onPress={() => YtmCore.audio(JSON.stringify({ type: 'Resume' }))}>
          <Text style={styles.button}>Play</Text>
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
