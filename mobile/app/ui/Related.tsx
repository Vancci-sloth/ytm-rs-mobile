// Now playing's Related panel (the desktop's `ui/related.rs`): the song playing's similar
// songs as rows, and its playlists and artists as cards scrolling sideways, as the core
// has them (mobile/rust/src/content/related.rs). A song tapped plays.
import { memo } from 'react';
import { ScrollView, Text, View } from 'react-native';
import { act, relatedRetry, useRelated, type Track } from '../core';
import { useTheme } from '../theme';
import { Chip } from './controls';
import { CardsShelf, ShelfHeader } from './Shelf';
import { SongRow } from './SongRow';

const openSong = (_: number, track: Track) => act({ type: 'Open', target: { Song: track } });

export const RelatedPanel = memo(function RelatedPanel({ onScroll }: { onScroll(): void }) {
  const t = useTheme();
  const r = useRelated();
  if (!r) return null;
  if (r.load !== 'ready') {
    return (
      <View style={{ padding: 8 }}>
        <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{r.text}</Text>
        {r.load === 'failed' ? (
          <View style={{ marginTop: 6, flexDirection: 'row' }}>
            <Chip label={r.retry} selected={false} onPress={relatedRetry} />
          </View>
        ) : null}
      </View>
    );
  }
  return (
    <ScrollView onScrollBeginDrag={onScroll} contentContainerStyle={{ paddingBottom: 12 }}>
      {r.shelves.map((s) =>
        s.cards ? (
          <View key={s.key} style={{ marginBottom: 16 }}>
            <CardsShelf title={s.title} strapline={s.strapline} strapThumb={s.strapThumb} cards={s.cards} />
          </View>
        ) : s.tracks?.length ? (
          <View key={s.key} style={{ marginBottom: 16 }}>
            <ShelfHeader title={s.title} strapline={s.strapline} />
            {s.tracks.map((track) => (
              <SongRow key={track.id} track={track} onPress={openSong} />
            ))}
          </View>
        ) : null,
      )}
    </ScrollView>
  );
});
