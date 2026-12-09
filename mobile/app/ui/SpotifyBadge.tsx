// The Spotify logo (`transfer::badge`), for the transfer's page and its Settings row.
import { View } from 'react-native';
import { Shape } from './Rating';

/** Spotify's green. */
const SPOTIFY = 'rgb(30,215,96)';

/** A green rounded square with the logo's three arcs. */
export function SpotifyBadge({ size }: { size: number }) {
  return (
    <View style={{ width: size, height: size, borderRadius: size * 0.27, backgroundColor: SPOTIFY }}>
      <Shape kind="spotify" size={size} color="rgb(11,11,11)" />
    </View>
  );
}
