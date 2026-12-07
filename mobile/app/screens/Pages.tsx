// The page shown, by the frame's page (mobile/rust/src/shell.rs). Content screens come
// with milestone 6 (docs/mobile/PLAN.md); until then a page is its frame and Search finds
// songs to play.
import { useCallback, useEffect, useState } from 'react';
import { FlatList, Pressable, RefreshControl, ScrollView, Text, TextInput, View } from 'react-native';
import { go, player, request, tr, useCurrent, useResponses, useShell, type Page, type Track } from '../core';
import { useTheme } from '../theme';
import { Cover } from '../ui/Cover';
import { fmtTime } from '../ui/time';

function Search({ query }: { query: string }) {
  const t = useTheme();
  const current = useCurrent();
  const [text, setText] = useState(query);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [error, setError] = useState('');

  useEffect(() => {
    setText(query);
    setTracks([]);
    setError('');
    if (query) request({ type: 'Search', query });
  }, [query]);

  useResponses(
    useCallback((r: any) => {
      if (r.type === 'Search') setTracks(r.tracks);
      else if (r.type === 'Error') setError(r.text);
    }, []),
  );

  const c = t.color;
  return (
    <View style={{ flex: 1 }}>
      <TextInput
        style={[
          t.font('regular', 14),
          {
            marginHorizontal: 16,
            marginVertical: 8,
            paddingHorizontal: 16,
            height: 42,
            backgroundColor: t.glass(t.tokens.preset.app.search_alpha ?? 0.09),
            color: c.text,
            borderRadius: t.tokens.preset.app.search_radius ?? t.tokens.radius.widget,
          },
        ]}
        autoFocus={!query}
        placeholder={tr('nav-search-music')}
        placeholderTextColor={c.textFaint}
        selectionColor={c.accent}
        value={text}
        onChangeText={setText}
        onSubmitEditing={() => text.trim() && go({ kind: 'Search', id: text.trim() })}
        returnKeyType="search"
      />
      {error ? <Text style={[t.font('regular', 12.5), { color: c.textDim, marginHorizontal: 16 }]}>{error}</Text> : null}
      <FlatList
        data={tracks}
        keyboardShouldPersistTaps="handled"
        keyExtractor={(tr) => tr.id}
        contentContainerStyle={{ paddingHorizontal: 8, paddingBottom: 16 }}
        renderItem={({ item, index }) => {
          const playing = current?.id === item.id;
          return (
            <Pressable
              style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', height: 56, paddingHorizontal: 8, borderRadius: 8, backgroundColor: pressed || playing ? t.glass(0.07) : 'transparent' })}
              onPress={() => player({ type: 'PlayList', tracks, start: index })}
            >
              <Cover thumbs={item.thumbs} side={40} radius={t.tokens.radius.thumb} />
              <View style={{ flex: 1, marginLeft: 12 }}>
                <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: playing ? c.accent : c.text }]}>
                  {item.title}
                </Text>
                <Text numberOfLines={1} style={[t.font('regular', 13), { color: c.textDim }]}>
                  {item.artists.map((a) => a.name).join(', ')}
                </Text>
              </View>
              {item.duration ? <Text style={[t.font('regular', 13), { color: c.textDim, marginLeft: 8 }]}>{fmtTime(item.duration)}</Text> : null}
            </Pressable>
          );
        }}
      />
    </View>
  );
}

/** A page still to come: its frame, and pulling it down reloads it as the tab tapped again does. */
function Empty({ page }: { page: Page }) {
  const t = useTheme();
  return (
    <ScrollView
      contentContainerStyle={{ flexGrow: 1 }}
      refreshControl={<RefreshControl refreshing={false} onRefresh={() => void go(page)} colors={[t.color.accent]} progressBackgroundColor={t.color.menuSolid} />}
    />
  );
}

export function PageView() {
  const frame = useShell();
  if (frame.settingsOpen) return <Empty page={{ kind: 'Settings' }} />;
  const page = frame.page;
  if (page.kind === 'Search') return <Search query={page.id} />;
  return <Empty page={page} />;
}
