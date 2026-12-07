// Library (`pages::library`): its tabs as chips, swapped in place (not a page of the way
// back). Signed out, every tab but Downloads asks to sign in, as the desktop's does; the
// account's tabs come with signing in (docs/mobile/PLAN.md, milestone 8), Downloads with
// milestone 10.
import { View } from 'react-native';
import { go, shell, tr, useContent, type LibTab, type Page } from '../core';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { Chip, Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { useCardWidth } from '../ui/Shelf';
import { Note, PageScroll, PageTitle, Placeholder } from './common';

/** `LibTab::ALL`, with their names (Podcasts only while podcasts are shown: Settings, milestone 9). */
const TABS: [LibTab, string][] = [
  ['Playlists', 'nav-playlists'],
  ['Saved', 'nav-songs'],
  ['Songs', 'nav-liked-songs'],
  ['Albums', 'nav-albums'],
  ['Artists', 'nav-artists'],
  ['History', 'nav-history'],
  ['Uploads', 'nav-uploads'],
  ['Downloads', 'settings-downloads'],
];

export function Library({ tab }: { tab: LibTab }) {
  const page: Page = { kind: 'Library', id: tab };
  const view = useContent(page);
  const card = useCardWidth();
  const signedIn = view.state.signedIn;
  return (
    <PageScroll>
      <PageTitle text={tr('nav-library')} />
      <View style={{ height: 12 }} />
      <ArriveGroup style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
        {TABS.map(([id, label], i) => (
          <Arrive key={id} seq={i} rise={6}>
            <Chip label={tr(label)} selected={id === tab} onPress={() => (id === tab ? go(page) : shell({ type: 'Swap', page: { kind: 'Library', id } }))} />
          </Arrive>
        ))}
      </ArriveGroup>
      <View style={{ height: 12 }} />
      {!signedIn && tab !== 'Downloads' ? (
        <View style={{ alignItems: 'flex-start' }}>
          <Note text={tr('nav-library-sign-in')} top={10} />
          <View style={{ height: 12 }} />
          <Pill label={tr('settings-sign-in-with-google')} glyph={I.CIRCLE_USER} primary onPress={() => go({ kind: 'Settings' })} />
        </View>
      ) : tab === 'Downloads' ? (
        <Note text={tr('nav-no-downloads')} top={20} />
      ) : (
        <Placeholder state={view.state} rows={2} card={card} />
      )}
    </PageScroll>
  );
}
