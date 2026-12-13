// "Synced from Spotify" on a synced playlist's own page (`transfer::synced_tag`): a small
// pill under its title with Spotify's badge; tapped, the playlist's sync menu comes up as
// a sheet (Check now, the review waiting, Remove songs removed on Spotify, Stop syncing).
// What it says and holds is the core's (mobile/rust/src/transfer_view.rs).
import { Pressable, Text, View } from 'react-native';
import { transferAct, type MenuItem } from '../core';
import { useTheme } from '../theme';
import { openItems } from './Menu';
import { SpotifyBadge } from './SpotifyBadge';

export type Synced = { label: string; name: string; head: { title: string; sub: string }; items: MenuItem[] };

export function SyncedTag({ tag }: { tag: Synced }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tag.name}
      onPress={(e) => openItems(tag.items, e.nativeEvent.pageX, e.nativeEvent.pageY, tag.head, transferAct)}
      hitSlop={6}
      style={{ alignSelf: 'center', marginTop: 8 }}
    >
      {({ pressed }) => (
        <View style={{ height: 24, borderRadius: 12, paddingLeft: 6, paddingRight: 10, flexDirection: 'row', alignItems: 'center', columnGap: 6, backgroundColor: t.glass(pressed ? 0.14 : 0.08) }}>
          <SpotifyBadge size={14} />
          <Text numberOfLines={1} style={[t.font('semibold', 12), { color: t.color.textDim }]}>
            {tag.label}
          </Text>
        </View>
      )}
    </Pressable>
  );
}
