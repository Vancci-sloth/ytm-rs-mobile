// A description's closing credit (Wikipedia's), on a line of its own under the text, small
// and dim (`widgets::credit_line`): the pieces with an address open it in the browser.
import { Linking, Text, type StyleProp, type TextStyle } from 'react-native';
import { useTheme } from '../theme';

/** The credit's pieces as the core sends them (`model::split_credit`). */
export type Credit = { text: string; url: string | null }[];

export function CreditLine({ credit, style }: { credit?: Credit | null; style?: StyleProp<TextStyle> }) {
  const t = useTheme();
  if (!credit?.length) return null;
  return (
    <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 8 }, style]}>
      {credit.map((p, i) => {
        const url = p.url;
        const gap = i ? ' ' : '';
        if (!url) return gap + p.text;
        return (
          <Text key={i}>
            {gap}
            <Text accessibilityRole="link" onPress={() => void Linking.openURL(url).catch(() => {})} suppressHighlighting style={{ textDecorationLine: 'underline' }}>
              {p.text}
            </Text>
          </Text>
        );
      })}
    </Text>
  );
}
