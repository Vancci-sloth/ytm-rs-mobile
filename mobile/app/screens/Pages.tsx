// The page shown, by the frame's page (mobile/rust/src/shell.rs). What each shows is the
// core's (mobile/rust/src/content.rs), Listen together's the player's room
// (screens/Jam.tsx), Your Recap's the count's and YouTube Music's (screens/Recap.tsx). Settings is its own screen (screens/Settings.tsx), the Spotify transfer too (screens/Transfer.tsx).
import { Fragment } from 'react';
import { RefreshControl, ScrollView } from 'react-native';
import { go, useShell, type Page } from '../core';
import { useTheme } from '../theme';
import { Artist } from './Artist';
import { Collection } from './Collection';
import { Explore, Home, Mood } from './Home';
import { Jam } from './Jam';
import { Recap } from './Recap';
import { Library } from './Library';
import { Search } from './Search';
import { Settings } from './Settings';
import { Transfer } from './Transfer';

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

/** Each visit draws the page anew, as the desktop's does (its scroll at the top, its
 * things arriving again), even from one album to another. */
export function PageView() {
  const frame = useShell();
  if (frame.settingsOpen) return <Settings />;
  return <Fragment key={frame.visits}>{pageOf(frame.page)}</Fragment>;
}

function pageOf(page: Page) {
  switch (page.kind) {
    case 'Home':
      return <Home />;
    case 'Explore':
      return <Explore />;
    case 'Mood':
      return <Mood params={page.id} />;
    case 'Search':
      return <Search query={page.id} />;
    case 'Album':
    case 'Playlist':
      return <Collection page={page} />;
    case 'Artist':
      return <Artist id={page.id} />;
    case 'Library':
      return <Library tab={page.id} />;
    case 'Transfer':
      return <Transfer />;
    case 'Jam':
      return <Jam />;
    case 'Recap':
      return <Recap />;
    default:
      return <Empty page={page} />;
  }
}

