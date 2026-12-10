// Library (`pages::library`): its tabs as chips, swapped in place (not a page of the way
// back). Signed out, every tab but Downloads asks to sign in, as the desktop's does.
// Signed in: Liked songs and Songs are lists like a playlist, History and Uploads their
// songs, the rest the account's cards. Downloads lists what's on the phone (Downloads.tsx).
// Uploading is still to come (a phone picks files where the desktop drops them).
import { Text, View, useWindowDimensions } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import { act, go, shell, tr, usePlayer, useContent, type Card as CardData, type LibTab, type Page } from '../core';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { Card } from '../ui/Card';
import { Chip, Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { openItems } from '../ui/Menu';
import { GUTTER, useCardWidth } from '../ui/Shelf';
import { FindTools, PlayPill, TrackList, type ListData, type SongsData } from './Collection';
import { Downloads, type DownloadsData } from './Downloads';
import { Note, PageScroll, PageTitle, Placeholder } from './common';
import { useTheme } from '../theme';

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

/** The account's cards (Playlists, Albums, Artists, Podcasts), in the order sorted. */
type CardsData = { cards: CardData[]; sort: ListData['sort']; newPlaylist: boolean };

function Head({ tab }: { tab: LibTab }) {
  const page: Page = { kind: 'Library', id: tab };
  return (
    <>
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
    </>
  );
}

/** The cards, side by side as many to a line as fit (`horizontal_wrapped`, 20 by 22 apart). */
function Grid({ cards }: { cards: CardData[] }) {
  const { width } = useWindowDimensions();
  const card = useCardWidth();
  const room = width - 2 * GUTTER;
  const cols = Math.max(2, Math.floor((room + 20) / (card + 20)));
  const w = Math.floor((room - 20 * (cols - 1)) / cols);
  return (
    <ArriveGroup style={{ flexDirection: 'row', flexWrap: 'wrap', columnGap: 20, rowGap: 22 }}>
      {cards.map((c, k) => (
        <Arrive key={`${k}-${JSON.stringify(c.target)}`} seq={k} rise={16}>
          <Card card={c} width={w} />
        </Arrive>
      ))}
    </ArriveGroup>
  );
}

function SortPill({ sort }: { sort: ListData['sort'] }) {
  if (!sort.options.length) return null;
  return (
    <Pill
      label={sort.label}
      onPress={(e) =>
        openItems(
          sort.options.map((o) => ({ glyph: o.on ? 'CHECK' : null, label: o.label, act: { type: 'Sort', sort: o.key }, choice: true })),
          e.nativeEvent.pageX,
          e.nativeEvent.pageY,
        )
      }
    />
  );
}

/** Liked songs and Songs: Play and Shuffle, find and sort, then the songs. */
function Songs({ tab, d }: { tab: LibTab; d: ListData }) {
  const p = usePlayer();
  const header = (
    <View>
      <Head tab={tab} />
      {d.tracks.length ? (
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
          <PlayPill p={p} target={d.target} tracks={d.tracks} sorted={d.sorted} />
          <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} />
        </View>
      ) : null}
      <FindTools d={d} />
      <View style={{ height: 10 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={d.complete && !d.tracks.length ? <Note text={tr('nav-empty')} top={20} /> : null} />;
}

/** Upload music (`pages.rs`, Library › Uploads): the system's picker, for songs to go
 * up to the account; the core leaves out the files YouTube Music doesn't take. */
async function pickUploads() {
  const r = await getDocumentAsync({ type: 'audio/*', multiple: true, copyToCacheDirectory: true });
  if (!r.canceled && r.assets.length) act({ type: 'UploadFiles', files: r.assets.map((a) => ({ uri: a.uri, name: a.name })) });
}

/** History and Uploads: their songs, found and sorted. Uploads has Upload music, and can
 * be shuffled. */
function Listed({ tab, d }: { tab: LibTab; d: SongsData }) {
  const t = useTheme();
  const header = (
    <View>
      <Head tab={tab} />
      {tab === 'Uploads' ? (
        <>
          <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
            <Pill label={tr('nav-upload-music')} glyph={I.UPLOAD} primary onPress={() => void pickUploads()} />
            {d.tracks.length ? <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} /> : null}
          </View>
          <Text style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 6 }]}>{tr('nav-upload-formats')}</Text>
        </>
      ) : null}
      <FindTools d={d} />
      <View style={{ height: 10 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={tab === 'Uploads' && !d.tracks.length ? <Note text={tr('nav-no-uploads')} top={20} /> : null} />;
}

export function Library({ tab }: { tab: LibTab }) {
  const page: Page = { kind: 'Library', id: tab };
  const view = useContent(page);
  const card = useCardWidth();
  const signedIn = view.state.signedIn;
  if (tab === 'Downloads' && view.data) return <Downloads d={view.data as DownloadsData} head={<Head tab={tab} />} />;
  if (signedIn && view.data && (tab === 'Songs' || tab === 'Saved')) return <Songs tab={tab} d={view.data as ListData} />;
  if (signedIn && view.data && (tab === 'History' || tab === 'Uploads')) return <Listed tab={tab} d={view.data as SongsData} />;
  const cards = signedIn ? (view.data as CardsData | null) : null;
  return (
    <PageScroll>
      <Head tab={tab} />
      {!signedIn && tab !== 'Downloads' ? (
        <View style={{ alignItems: 'flex-start' }}>
          <Note text={tr('nav-library-sign-in')} top={10} />
          <View style={{ height: 12 }} />
          <Pill label={tr('settings-sign-in-with-google')} glyph={I.CIRCLE_USER} primary onPress={() => act({ type: 'SignIn' })} />
        </View>
      ) : tab === 'Downloads' ? (
        <Note text={tr('nav-no-downloads')} top={20} />
      ) : cards ? (
        <>
          {cards.cards.length || cards.newPlaylist ? (
            <View style={{ flexDirection: 'row', alignItems: 'center' }}>
              {cards.newPlaylist ? <Pill label={tr('ui-new-playlist')} onPress={() => act({ type: 'NewPlaylist', tracks: [] })} /> : null}
              <View style={{ flex: 1 }} />
              {cards.cards.length ? <SortPill sort={cards.sort} /> : null}
            </View>
          ) : null}
          <View style={{ height: 14 }} />
          <Grid cards={cards.cards} />
        </>
      ) : (
        <Placeholder state={view.state} rows={tab === 'Songs' || tab === 'Saved' || tab === 'History' || tab === 'Uploads' ? 1 : 2} card={card} />
      )}
    </PageScroll>
  );
}
