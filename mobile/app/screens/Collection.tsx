// An album or playlist page (`pages::collection`), and Library's Liked songs and Songs,
// which are kept as playlists: the header (cover above the text on a phone), its buttons,
// the find box and sort, then the songs. What's kept, loaded, found and sorted is the
// core's (mobile/rust/src/content.rs, over the desktop's lists.rs and find.rs).
import { useEffect, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { BackHandler, FlatList, Modal, Pressable, RefreshControl, ScrollView, Text, TextInput, View, useWindowDimensions } from 'react-native';
import { act, tr, usePlayer, useContent, useInsets, useRatings, type Link, type Page, type PlayerState, type Target, type Thumb, type Track } from '../core';
import { LinearGradient } from 'expo-linear-gradient';
import { colorOf, useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { activeState } from '../ui/Card';
import { Cover } from '../ui/Cover';
import { GlyphButton, IconButton, Pill, RoundButton } from '../ui/controls';
import { I, Icon } from '../ui/icon';
import { openItems } from '../ui/Menu';
import { PlayButton } from '../ui/PlayButton';
import { Heart } from '../ui/Rating';
import { Carried, Grip, lineAt, useRowDrag } from '../ui/rowDrag';
import { GUTTER } from '../ui/Shelf';
import { SkeletonRows } from '../ui/skeleton';
import { setTopHero, TOP_H, topHeroScroll } from '../ui/TopBar';
import { Linked, SongRow } from '../ui/SongRow';
import { Note, Placeholder } from './common';

export type ListData = {
  id: string;
  isAlbum: boolean;
  own: boolean;
  /** Its Download: what it says, and what it does (null: not a button). */
  download: { label: string; glyph: string; act: object | null } | null;
  /** More › Keep downloaded, for a playlist signed in. */
  keep: { glyph: string; label: string; act: object } | null;
  kind: string;
  title: string;
  byline: string;
  artists: Link[];
  stats: string | null;
  description: string | null;
  thumbs: Thumb[];
  mix: string | null;
  tracks: Track[];
  complete: boolean;
  receiving: boolean;
  target: Target;
  shown: number[] | null;
  sorted: number[] | null;
  find: { query: string; count: string | null } | null;
  sort: { label: string; options: { key: string; label: string; on: boolean }[] };
  /** Its Select, and while selecting, the picks; null where none can be picked. */
  select: Select | null;
  /** Your own playlist neither found in nor sorted: its rows can be dragged. */
  movable?: boolean;
};

/** Songs picked to act on together (`Selection`): their rows, and what the bar shows. */
export type Select =
  | { on: false }
  | { on: true; rows: number[]; label: string; any: boolean; all: boolean; allLiked: boolean; own: boolean; download: boolean };

/** Songs as a list shows them, found and sorted: an album's or playlist's, or a Library
 * tab's (History, Uploads). */
export type SongsData = Pick<ListData, 'tracks' | 'shown' | 'sorted' | 'find' | 'sort' | 'select' | 'movable' | 'complete' | 'receiving' | 'isAlbum'>;

/** The list's Play: pause or go on while it's what plays; else all of it from the top, in
 * the order it's sorted (`play_pill`, `play_all`). */
export function PlayPill({ p, target, tracks, sorted }: { p: PlayerState | null; target: Target; tracks: Track[]; sorted?: number[] | null }) {
  const active = activeState(p, target);
  return (
    <Pill
      label={tr(active ? 'ui-pause' : 'ui-play')}
      glyph={active ? I.PAUSE : I.PLAY}
      primary
      onPress={() => {
        if (active != null) act({ type: 'TogglePlay' });
        else if (sorted) act({ type: 'PlayFound', tracks: sorted.map((i) => tracks[i]), index: 0 });
        else if (tracks.length) act({ type: 'Play', tracks, index: 0 });
      }}
    />
  );
}

/** Find in this list (`ListFind::show`): 38 tall, the count of what it found at its end. */
function FindBox({ find }: { find: NonNullable<ListData['find']> }) {
  const t = useTheme();
  const { width } = useWindowDimensions();
  const [text, setText] = useState(find.query);
  const set = (q: string) => {
    setText(q);
    act({ type: 'Find', query: q });
  };
  return (
    <View style={{ width: Math.min(width - 2 * GUTTER, 260), height: 38, borderRadius: 19, backgroundColor: t.glass(0.09), flexDirection: 'row', alignItems: 'center' }}>
      <Icon glyph={I.SEARCH} size={15} color={t.color.textDim} style={{ marginLeft: 18 - 7.5, width: 15 }} />
      <TextInput
        value={text}
        onChangeText={set}
        placeholder={tr('ui-find-list')}
        placeholderTextColor={t.color.textFaint}
        selectionColor={t.color.accent}
        style={[t.font('regular', 14), { flex: 1, color: t.color.text, marginLeft: 34 - 18 - 7.5, paddingVertical: 0 }]}
      />
      {find.count ? <Text style={[t.font('regular', 12.5), { color: t.color.textFaint, marginHorizontal: 4 }]}>{find.count}</Text> : null}
      {text ? (
        <Pressable accessibilityLabel={tr('settings-clear')} onPress={() => set('')} hitSlop={6} style={({ pressed }) => ({ width: 26, height: 26, borderRadius: 13, marginRight: 6, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
          <Icon glyph={I.X} size={14} color={t.color.textDim} />
        </Pressable>
      ) : (
        <View style={{ width: 12 }} />
      )}
    </View>
  );
}

/** The sort pill and its choices, a tick on the one in use (`sort_pill`). */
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

/** Select, and Done while selecting (`select_pill`). */
function SelectPill({ select }: { select: Select }) {
  return <Pill label={tr(select.on ? 'ui-done' : 'ui-select')} glyph={I.LIST_CHECKS} onPress={() => act({ type: 'Select', on: !select.on })} />;
}

/** Find, sort and select, on a line of their own on a phone: the sort, Select, then the box. */
export function FindTools({ d }: { d: Pick<ListData, 'find' | 'sort' | 'select'> }) {
  if (!d.find && !d.sort.options.length && !d.select) return null;
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 10, marginTop: 10 }}>
      <SortPill sort={d.sort} />
      {d.select ? <SelectPill select={d.select} /> : null}
      {d.find ? <FindBox find={d.find} /> : null}
    </View>
  );
}

/** While selecting: a bar floating over the bottom of the list with what to do with the
 * picks, as icons (`selection_bar` on a narrow window). Back ends it, as Escape does. */
function SelectionBar({ s }: { s: Extract<Select, { on: true }> }) {
  const t = useTheme();
  const ratings = useRatings();
  const c = t.color;
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      act({ type: 'Select', on: false });
      return true;
    });
    return () => sub.remove();
  }, []);
  const doIt = (what: string) => act({ type: 'SelectionDo', what });
  return (
    <View pointerEvents="box-none" style={{ position: 'absolute', left: GUTTER, right: GUTTER, bottom: 14, alignItems: 'center' }}>
      <View
        style={{
          maxWidth: '100%',
          flexDirection: 'row',
          alignItems: 'center',
          backgroundColor: c.menuSolid,
          borderRadius: t.tokens.radius.menu,
          paddingLeft: 16,
          paddingRight: 4,
          paddingVertical: 4,
          elevation: 12,
          shadowColor: '#000',
          shadowOpacity: 0.45,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        <Text numberOfLines={1} style={[t.font('semibold', 14), { color: c.text, flexShrink: 1, marginRight: 6 }]}>
          {s.label}
        </Text>
        {s.any ? (
          <>
            <IconButton glyph={I.LIST_PLUS} size={18} color={c.text} label={tr('ui-add-playlist')} onPress={() => doIt('add')} />
            {s.own ? <IconButton glyph={I.LIST_MINUS} size={18} color={c.text} label={tr('ui-remove-playlist')} onPress={() => doIt('remove')} /> : null}
            <Heart
              liked={s.allLiked}
              confirm={!!ratings?.confirm}
              holdMs={ratings?.holdMs ?? 600}
              size={18}
              hit={34}
              color={c.text}
              fill={c.text}
              label={tr(s.allLiked ? 'ui-unlike' : 'ui-like')}
              onRate={() => doIt('like')}
            />
            <IconButton glyph={I.LIST_MUSIC} size={18} color={c.text} label={tr('ui-add-queue')} onPress={() => doIt('queue')} />
            {s.download ? <IconButton glyph={I.DOWNLOAD} size={18} color={c.text} label={tr('settings-download')} onPress={() => doIt('download')} /> : null}
          </>
        ) : null}
        <IconButton glyph={I.LIST_CHECKS} size={18} color={c.text} label={tr(s.all ? 'ui-select-none' : 'ui-select-all')} onPress={() => act({ type: 'SelectAll' })} />
        <IconButton glyph={I.X} size={18} color={c.text} label={tr('ui-done-selecting')} onPress={() => act({ type: 'Select', on: false })} />
      </View>
    </View>
  );
}

/** A long description: two lines, and More opens all of it (`Action::Description`). */
function Description({ title, text }: { title: string; text: string }) {
  const t = useTheme();
  const [cut, setCut] = useState(false);
  const [open, setOpen] = useState(false);
  return (
    <View style={{ marginTop: 10, alignItems: 'center' }}>
      <Text numberOfLines={2} onTextLayout={(e) => setCut(e.nativeEvent.lines.length > 2 || e.nativeEvent.lines.some((l, i) => i === 1 && l.text.endsWith('…')))} style={[t.font('regular', 13.5), { color: t.color.textDim, textAlign: 'center' }]}>
        {text}
      </Text>
      {cut ? (
        <Text onPress={() => setOpen(true)} style={[t.font('semibold', 13.5), { color: t.color.text, marginTop: 2 }]}>
          {tr('player-more')}
        </Text>
      ) : null}
      <Modal visible={open} transparent animationType="fade" onRequestClose={() => setOpen(false)}>
        <Pressable style={{ flex: 1, backgroundColor: t.shade(0.55), justifyContent: 'center', padding: 24 }} onPress={() => setOpen(false)}>
          <Pressable style={{ maxHeight: '80%', borderRadius: t.tokens.radius.menu, backgroundColor: t.color.menuSolid, padding: 24 }}>
            <Text style={[t.font('bold', 20), { color: t.color.text, marginBottom: 12 }]}>{title}</Text>
            <ScrollView>
              <Text selectable style={[t.font('regular', 14), { color: t.color.textDim }]}>
                {text}
              </Text>
            </ScrollView>
          </Pressable>
        </Pressable>
      </Modal>
    </View>
  );
}

function Header({ d }: { d: ListData }) {
  const t = useTheme();
  const p = usePlayer();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const app = t.tokens.preset.app ?? {};
  const first = d.tracks[0];
  const more = (x: number, y: number) =>
    openItems(
      [
        ...(d.tracks.length
          ? [
              { glyph: 'SKIP_FORWARD', label: tr('player-play-next'), act: { type: 'QueueCollection', target: d.target, next: true } },
              { glyph: 'LIST_MUSIC', label: tr('ui-add-queue'), act: { type: 'QueueCollection', target: d.target, next: false } },
            ]
          : []),
        { glyph: 'LINK', label: tr('ui-share'), act: { type: 'Share', target: d.target } },
        ...(d.keep ? [d.keep] : []),
        // Only your own playlists can be edited or deleted (`pages.rs`, `own`).
        ...(d.own
          ? [
              { glyph: 'SETTINGS', label: tr('ui-edit'), act: { type: 'EditPlaylist' } },
              { glyph: 'USERS', label: tr('ui-collaborate'), act: { type: 'Collaborate' } },
              { glyph: 'TRASH_2', label: tr('ui-delete'), act: { type: 'DeletePlaylist' } },
            ]
          : []),
      ],
      x,
      y,
    );
  // The cover from edge to edge and up under the top bar, fading into the page; then
  // the title in the middle, and round buttons with the big Play at their right, as
  // YouTube Music lays a list out.
  const side = Math.min(width, Math.max(240, height * 0.55));
  const bg = colorOf(t.color.bg);
  const wash = (a: number) => `rgba(${bg[0]},${bg[1]},${bg[2]},${a})`;
  const active = activeState(p, d.target);
  const play = () => {
    if (active != null) act({ type: 'TogglePlay' });
    else if (d.sorted) act({ type: 'PlayFound', tracks: d.sorted.map((i) => d.tracks[i]), index: 0 });
    else if (d.tracks.length) act({ type: 'Play', tracks: d.tracks, index: 0 });
  };
  const titlePx = Math.min(app.header_title_px ?? 40, 28);
  // What it is and how long, without what the byline has said already (its count of songs).
  const kind = d.kind ? d.kind.charAt(0) + d.kind.slice(1).toLowerCase() : '';
  const about = [kind, ...(d.stats ?? '').split(' • ').filter((part) => part && !d.byline.includes(part))].filter(Boolean).join(' • ');
  return (
    <View>
      <View style={{ marginHorizontal: -GUTTER, height: side, alignItems: 'center' }}>
        <Cover thumbs={d.thumbs} side={side} radius={0} />
        <LinearGradient pointerEvents="none" colors={[wash(0.62), wash(0)]} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: insets.top + TOP_H + 36 }} />
        <LinearGradient pointerEvents="none" colors={[wash(0), wash(0.72), wash(1)]} locations={[0, 0.7, 1]} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: side * 0.5 }} />
      </View>
      {/* The wash goes on under the picture, into the page's own background. */}
      <LinearGradient pointerEvents="none" colors={[wash(1), wash(0)]} style={{ position: 'absolute', left: -GUTTER, right: -GUTTER, top: side, height: 150 }} />
      <View style={{ marginTop: -titlePx * 1.5, alignItems: 'center' }}>
        <Text numberOfLines={2} style={[t.font(app.header_title_weight ?? 'bold', titlePx), { color: t.color.text, textAlign: 'center', lineHeight: titlePx * 1.2 }]}>
          {d.title}
        </Text>
        <View style={{ height: 8 }} />
        <Linked text={d.byline} links={d.artists} style={{ ...t.font('semibold', 14.5), textAlign: 'center' }} color={t.color.text} lines={2} />
        <Text numberOfLines={1} style={[t.font('regular', 13.5), { color: t.color.textDim, textAlign: 'center', marginTop: 3 }]}>
          {about}
        </Text>
      </View>
      {d.description ? <Description title={d.title} text={d.description} /> : null}
      <View style={{ height: 18 }} />
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        {d.download ? <RoundButton glyph={(I as Record<string, string>)[d.download.glyph] ?? I.DOWNLOAD} label={d.download.label} onPress={() => d.download?.act && act(d.download.act)} /> : null}
        {first ? <RoundButton glyph={I.RADIO} label={tr('ui-radio')} onPress={() => act(d.mix ? { type: 'Mix', track: first, mix: d.mix } : { type: 'Radio', track: first })} /> : null}
        <RoundButton glyph={I.ELLIPSIS_VERTICAL} label={tr('ui-more-options')} onPress={(e) => more(e.nativeEvent.pageX, e.nativeEvent.pageY)} />
        <View style={{ flex: 1 }} />
        {d.tracks.length ? <GlyphButton glyph={I.SHUFFLE} size={24} label={tr('ui-shuffle')} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} /> : null}
        <PlayButton radius={28} playing={active === true} buffering={false} onPress={play} />
      </View>
      {/* A download under way says how far it is. */}
      {d.download && d.download.glyph !== 'DOWNLOAD' ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 8 }]}>{d.download.label}</Text> : null}
      <FindTools d={d} />
      <View style={{ height: 22 }} />
    </View>
  );
}

/** The songs of a list (`pages::list`): a tap plays the list from there, or what's shown of it
 * once it's narrowed or sorted. */
/** `hero`: the header's picture runs under the top bar, which is told how far the list
 * has scrolled. */
export function TrackList({ d, header, footer, hero }: { d: SongsData; header: ReactNode; footer?: ReactNode; hero?: boolean }) {
  const t = useTheme();
  const { width } = useWindowDimensions();
  const shown = d.shown ?? d.tracks.map((_, i) => i);
  const sel = d.select?.on ? d.select : null;
  const picked = sel ? new Set(sel.rows) : null;
  const rowH = t.tokens.preset.app?.row_look?.height ?? 56;
  const insets = useInsets();
  // Your own playlist's rows, by their grips, as shown (`list`, `movable`); a gap past the
  // last row on show is the end of the whole list.
  const list = useRef<FlatList<number>>(null);
  const box = useRef<ComponentRef<typeof View>>(null);
  const drag = useRowDrag({ list, box }, shown.length, rowH + 6, (from, gap) => {
    const i = shown[from];
    if (d.tracks[i]) act({ type: 'PlaylistMove', from: i, gap: shown[gap] ?? d.tracks.length, id: d.tracks[i].id });
  });
  const movable = !!d.movable && !sel;
  return (
    <View ref={box} style={{ flex: 1 }}>
    <ArriveGroup style={{ flex: 1 }}>
    <FlatList
      ref={list}
      data={shown}
      extraData={[d.select, drag.at, movable]}
      scrollEnabled={drag.scrollEnabled}
      onScroll={(e) => {
        drag.onScroll(e);
        if (hero) topHeroScroll(e.nativeEvent.contentOffset.y);
      }}
      scrollEventThrottle={16}
      keyExtractor={(i) => `${d.tracks[i].id}-${i}`}
      ListHeaderComponent={<>{header}</>}
      ListFooterComponent={
        <>
          {d.receiving ? <SkeletonRows n={3} width={width - 2 * GUTTER} /> : null}
          {footer}
          <View style={{ height: sel ? 100 : 40 }} />
        </>
      }
      contentContainerStyle={{ paddingHorizontal: GUTTER }}
      refreshControl={<RefreshControl refreshing={false} progressViewOffset={hero ? insets.top + TOP_H : 0} onRefresh={() => act({ type: 'Refresh' })} colors={[t.color.accent]} progressBackgroundColor={t.color.menuSolid} />}
      initialNumToRender={14}
      windowSize={11}
      renderItem={({ item: i, index: k }) => (
          <Arrive seq={k} rise={10}>
            <SongRow
              track={d.tracks[i]}
              numbered={d.isAlbum}
              row={i}
              picked={picked ? picked.has(i) : undefined}
              grip={movable ? <Grip drag={drag} row={k} height={rowH} /> : undefined}
              lifted={drag.at?.from === k}
              line={lineAt(drag.at, k, shown.length)}
              onPress={() => {
                if (picked) act({ type: 'SelectRow', row: i });
                else if (d.shown) act({ type: 'PlayFound', tracks: d.shown.map((j) => d.tracks[j]), index: k });
                else act({ type: 'Play', tracks: d.tracks, index: i });
              }}
            />
          </Arrive>
      )}
    />
    </ArriveGroup>
    <Carried drag={drag} track={drag.at ? d.tracks[shown[drag.at.from]] : undefined} height={rowH} inset={GUTTER} />
    {sel ? <SelectionBar s={sel} /> : null}
    </View>
  );
}

export function Collection({ page }: { page: Page }) {
  const view = useContent<ListData>(page);
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const d = view.data;
  // The top bar takes the title once the one under the cover has gone under it.
  const title = d?.title;
  const at = Math.min(width, Math.max(240, height * 0.55)) - insets.top - TOP_H;
  useEffect(() => {
    if (title != null) setTopHero({ title, at });
    return () => setTopHero(null);
  }, [title, at]);
  if (!d)
    return (
      <View style={{ paddingHorizontal: GUTTER, paddingTop: insets.top + TOP_H }}>
        <Placeholder state={view.state} rows={1} card={232} />
      </View>
    );
  return <TrackList hero d={d} header={<Header d={d} />} footer={d.complete && !d.tracks.length ? <Note text={tr('nav-empty')} top={20} /> : null} />;
}
