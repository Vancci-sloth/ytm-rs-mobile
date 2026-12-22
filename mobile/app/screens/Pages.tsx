// The page shown, by the frame's page (mobile/rust/src/shell.rs). What each shows is the
// core's (mobile/rust/src/content.rs), Listen together's the player's room
// (screens/Jam.tsx), Your Recap's the count's and YouTube Music's (screens/Recap.tsx). Settings is its own screen (screens/Settings.tsx), the Spotify transfer too (screens/Transfer.tsx).
import { Fragment, memo, useMemo } from 'react';
import { RefreshControl, ScrollView } from 'react-native';
import { go, useShell, type Page } from '../core';
import { useTheme } from '../theme';
import { Artist } from './Artist';
import { Collection } from './Collection';
import { Explore, Home, Mood } from './Home';
import { Library } from './Library';
import { Search } from './Search';

/** The pages the app hardly ever opens on: their code is read the first time one is shown,
 * right then, so there's nothing to wait for on screen, and not as the app starts. */
/* eslint-disable @typescript-eslint/no-require-imports -- an import would read it as the app starts */
const rare = {
  get Jam() {
    return (require('./Jam') as typeof import('./Jam')).Jam;
  },
  get Recap() {
    return (require('./Recap') as typeof import('./Recap')).Recap;
  },
  get Settings() {
    return (require('./Settings') as typeof import('./Settings')).Settings;
  },
  get Transfer() {
    return (require('./Transfer') as typeof import('./Transfer')).Transfer;
  },
};
/* eslint-enable @typescript-eslint/no-require-imports */
function Rare({ page }: { page: keyof typeof rare }) {
  const Screen = rare[page];
  return <Screen />;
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

/** Each visit draws the page anew, as the desktop's does (its scroll at the top, its
 * things arriving again), even from one album to another. The page is the same element
 * for as long as it's the same visit: the frame changing around it (Now playing opening,
 * a song starting) doesn't draw it again. */
export const PageView = memo(function PageView() {
  const frame = useShell();
  const page = useMemo(() => pageOf(frame.page), [frame.page]);
  if (frame.settingsOpen) return <Rare page="Settings" />;
  return <Fragment key={frame.visits}>{page}</Fragment>;
});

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
      return <Rare page="Transfer" />;
    case 'Jam':
      return <Rare page="Jam" />;
    case 'Recap':
      return <Rare page="Recap" />;
    default:
      return <Empty page={page} />;
  }
}

