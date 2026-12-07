// Home (`pages::home`), Explore (`pages::explore`) and a Moods & genres page
// (`pages::mood`): what they show is the core's (mobile/rust/src/content.rs).
import { Pressable, Text, View } from 'react-native';
import { act, go, tr, useContent, type Card, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { Chip } from '../ui/controls';
import { CardsShelf, ShelfHeader, SongGrid, useCardWidth, useRoom } from '../ui/Shelf';
import { Skeleton } from '../ui/skeleton';
import { Note, PageScroll, PageTitle, Placeholder } from './common';

type ShelfData = { key: string; title: string; strapline?: string | null; strapThumb?: string | null; cards?: Card[]; tracks?: Track[]; rows?: number; morePicks?: boolean };

/** Shelves of cards and of songs, in the server's order. */
export function Shelves({ shelves, feed }: { shelves: ShelfData[]; feed?: string | null }) {
  return (
    <>
      {shelves.map((s) =>
        s.cards ? (
          <CardsShelf key={`${feed}-${s.key}`} title={s.title} strapline={s.strapline} strapThumb={s.strapThumb} cards={s.cards} />
        ) : (
          <SongGrid
            key={`${feed}-${s.key}`}
            title={s.title}
            strapline={s.strapline}
            tracks={s.tracks ?? []}
            rows={s.rows ?? 4}
            onEnd={s.morePicks ? () => act({ type: 'MorePicks' }) : undefined}
          />
        ),
      )}
    </>
  );
}

type HomeData = {
  chips: { title: string; params: string | null; selected: boolean }[];
  skeleton: boolean;
  shelves: ShelfData[];
  feed: string | null;
  more: boolean;
  loadingMore: boolean;
};

export function Home() {
  const view = useContent<HomeData>({ kind: 'Home' });
  const card = useCardWidth();
  const h = view.data;
  return (
    <PageScroll onNearEnd={() => h?.more && !h.loadingMore && act({ type: 'HomeMore' })}>
      {h?.chips.length ? (
        <ArriveGroup style={{ flexDirection: 'row', flexWrap: 'wrap', paddingTop: 6 }}>
          {h.chips.map((c, i) => (
            <Arrive key={c.title} seq={i} rise={6} style={{ marginRight: 10, marginBottom: 10 }}>
              <Chip label={c.title} selected={c.selected} onPress={() => act({ type: 'HomeChip', params: c.selected ? null : c.params })} />
            </Arrive>
          ))}
        </ArriveGroup>
      ) : null}
      {!h || h.skeleton ? (
        <Placeholder state={view.state} rows={3} card={card} />
      ) : (
        <>
          {h.shelves.length === 0 ? <Note text={tr('nav-empty')} /> : null}
          <Shelves shelves={h.shelves} feed={h.feed} />
          {h.loadingMore ? <Skeleton rows={1} card={card} /> : null}
        </>
      )}
    </PageScroll>
  );
}

type ExploreData = {
  newTitle: string;
  newAlbums: Card[];
  top: Track[];
  charts: Card[];
  moods: { title: string; moods: { title: string; params: string; color: string }[] }[];
};

/** A group of Moods & genres: buttons in as many columns as fit, each opening its page. */
function MoodGrid({ title, moods }: { title: string; moods: ExploreData['moods'][number]['moods'] }) {
  const t = useTheme();
  const w = useRoom();
  // At least two across on a phone (ui-spec §2.3: 150 rather than 190).
  const cols = Math.max(1, Math.floor((w + 14) / (150 + 14)));
  const bw = Math.max(60, (w - 14 * (cols - 1)) / cols - 0.5);
  const radius = Math.min(12, Math.max(4, t.tokens.radius.widget * 0.4));
  return (
    <ArriveGroup>
      <Arrive seq={0} rise={10}>
        <ShelfHeader title={title} />
      </Arrive>
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', marginTop: 2 }}>
        {moods.map((m, i) => (
          <Arrive key={m.params} seq={1 + Math.floor(i / 2)} rise={10} style={{ marginRight: (i + 1) % cols ? 14 : 0, marginBottom: 14 }}>
            <Pressable onPress={() => go({ kind: 'Mood', id: m.params })} accessibilityRole="button" accessibilityLabel={m.title}>
              {({ pressed }) => (
                <View style={{ width: bw, height: 48, borderRadius: radius, overflow: 'hidden', backgroundColor: t.glass(0.08 + 0.06 * (pressed ? 1 : 0)), justifyContent: 'center' }}>
                  <View style={{ position: 'absolute', left: 0, top: 0, bottom: 0, width: 6, backgroundColor: m.color }} />
                  <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text, marginLeft: 20, marginRight: 8 }]}>
                    {m.title}
                  </Text>
                </View>
              )}
            </Pressable>
          </Arrive>
        ))}
      </View>
    </ArriveGroup>
  );
}

export function Explore() {
  const view = useContent<ExploreData>({ kind: 'Explore' });
  const card = useCardWidth();
  const e = view.data;
  return (
    <PageScroll>
      <PageTitle text={tr('nav-explore')} />
      {!e ? (
        <Placeholder state={view.state} rows={2} card={card} />
      ) : (
        <>
          <CardsShelf title={e.newTitle} cards={e.newAlbums} />
          {e.top.length ? <SongGrid title={tr('nav-top-songs')} tracks={e.top} rows={4} /> : null}
          <CardsShelf title={tr('nav-charts')} cards={e.charts} />
          {e.moods.map((g) => (
            <MoodGrid key={g.title} title={g.title} moods={g.moods} />
          ))}
        </>
      )}
    </PageScroll>
  );
}

export function Mood({ params }: { params: string }) {
  const view = useContent<{ title: string; shelves: ShelfData[] }>({ kind: 'Mood', id: params });
  const card = useCardWidth();
  const m = view.data;
  return (
    <PageScroll>
      {!m ? (
        <Placeholder state={view.state} rows={3} card={card} />
      ) : (
        <>
          <PageTitle text={m.title} />
          <Shelves shelves={m.shelves} feed={params} />
        </>
      )}
    </PageScroll>
  );
}
