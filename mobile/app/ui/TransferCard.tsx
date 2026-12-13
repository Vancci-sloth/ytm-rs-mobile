// The card that follows the Spotify transfer while browsing (`transfer::sidebar_card`): the
// desktop's sits in its sidebar above Settings, the phone's above the player. Its badge,
// what it's doing (in the accent when songs wait for a look), its progress; tapped, the
// transfer's page. Not on that page itself. With no transfer, a synced playlist that
// needs a look (`synced_card`): its name and why, without a bar.
import { Pressable, Text, View } from 'react-native';
import { go, useShell, useTransferCard } from '../core';
import { useTheme } from '../theme';
import { GUTTER } from './Shelf';
import { SpotifyBadge } from './SpotifyBadge';

export function TransferCard() {
  const t = useTheme();
  const card = useTransferCard();
  const frame = useShell();
  if (!card || frame.page.kind === 'Transfer' || frame.settingsOpen) return null;
  if (card.synced)
    return (
      <Pressable onPress={() => go({ kind: 'Transfer' })} accessibilityRole="button" accessibilityLabel={`${card.title}, ${card.status}`} style={{ marginHorizontal: GUTTER, marginTop: 6, marginBottom: 6 }}>
        {({ pressed }) => (
          <View style={{ height: 52, borderRadius: t.corner(12), backgroundColor: t.glass(0.06 + 0.04 * (pressed ? 1 : 0)), borderWidth: 1, borderColor: t.glass(0.1), paddingHorizontal: 12, flexDirection: 'row', alignItems: 'center' }}>
            <SpotifyBadge size={20} />
            <View style={{ flex: 1, marginLeft: 16 }}>
              <Text numberOfLines={1} style={[t.font('semibold', 13), { color: t.color.text }]}>
                {card.title}
              </Text>
              <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.accent, marginTop: 2 }]}>
                {card.status}
              </Text>
            </View>
          </View>
        )}
      </Pressable>
    );
  return (
    <Pressable onPress={() => go({ kind: 'Transfer' })} accessibilityRole="button" accessibilityLabel={card.title} style={{ marginHorizontal: GUTTER, marginTop: 6, marginBottom: 6 }}>
      {({ pressed }) => (
        <View style={{ height: 58, borderRadius: t.corner(12), backgroundColor: t.glass(0.06 + 0.04 * (pressed ? 1 : 0)), borderWidth: 1, borderColor: t.glass(0.1), paddingHorizontal: 12 }}>
          <View style={{ height: 44, flexDirection: 'row', alignItems: 'center' }}>
            <SpotifyBadge size={20} />
            <Text numberOfLines={1} style={[t.font('semibold', 13), { color: t.color.text, flex: 1, marginLeft: 16, marginRight: 8 }]}>
              {card.title}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', 12), { color: card.review ? t.color.accent : t.color.textDim }]}>
              {card.status}
            </Text>
          </View>
          <View style={{ height: 4, borderRadius: 2, backgroundColor: t.glass(0.14), overflow: 'hidden' }}>
            <View style={{ width: `${Math.round(card.frac * 1000) / 10}%`, height: 4, borderRadius: 2, backgroundColor: t.color.accent }} />
          </View>
        </View>
      )}
    </Pressable>
  );
}
