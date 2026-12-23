// An album or playlist page (`pages::collection`), and Library's Liked songs and Songs,
// which are kept as playlists: the header (cover above the text on a phone), its buttons,
// the find box and sort, then the songs. What's kept, loaded, found and sorted is the
// core's (mobile/rust/src/content.rs, over the desktop's lists.rs and find.rs).
import { useCallback, useEffect, useMemo, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { BackHandler, FlatList, Modal, Pressable, RefreshControl, ScrollView, Text, TextInput, View, useWindowDimensions, type GestureResponderEvent } from 'react-native';
import { act, tr, useContent, useInsets, useRatingsOf, type Link, type Page, type Target, type Thumb, type Track } from '../core';
import { LinearGradient } from 'expo-linear-gradient';
import { colorOf, useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { useActive } from '../ui/Card';
import { Cover } from '../ui/Cover';
import { CoverPreview } from '../ui/CoverPreview';
import { IconButton, Pill, RoundButton } from '../ui/controls';
import { CreditLine, type Credit } from '../ui/CreditLine';
import { I, Icon, M, MIcon } from '../ui/icon';
import { openItems } from '../ui/Menu';
import { PlayButton } from '../ui/PlayButton';
import { Heart } from '../ui/Rating';
import { Carried, dragWindow, lineAt, useRowDrag } from '../ui/rowDrag';
import { GUTTER } from '../ui/Shelf';
import { SkeletonRows } from '../ui/skeleton';
import { setTopHero, TOP_H, topHeroScroll, useScrolledPast } from '../ui/TopBar';
import { Linked, SongRow } from '../ui/SongRow';
import { SyncedTag, type Synced } from '../ui/SyncedTag';
import { Note, Placeholder } from './common';

export type ListData = {
  id: string;
  isAlbum: boolean;
  own: boolean;
  /** More › Export: a playlist (not an album or a show). */
  export?: boolean;
  /** Its Download: what it says, and what it does (null: not a button). */
  download: { label: string; glyph: string; act: object | null } | null;
  /** More › Keep downloaded, for a playlist signed in. */
  keep: { glyph: string; label: string; act: object } | null;
  /** More › Hide from Library, or Show in Library, for a playlist in it. */
  hide?: { glyph: string | null; label: string; act: object } | null;
  /** Someone else's playlist, signed in: Save to library, or Remove from library. */
  save?: { saved: boolean; label: string; act: object } | null;
  /** A playlist played partway and left: Resume, from the song it got to (`index`). */
  resume?: { label: string; from: string; index: number } | null;
  kind: string;
  title: string;
  byline: string;
  artists: Link[];
  stats: string | null;
  description: string | null;
  /** The description's closing credit (Wikipedia's), taken off it. */
  credit?: Credit;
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
  /** History as played: the days it's filed under, each with the row it starts at. */
  days?: { at: number; label: string }[] | null;
  /** Kept in sync with a Spotify playlist: its tag and sync menu (ui/SyncedTag.tsx). */
  synced?: Synced | null;
};

/** Songs picked to act on together (`Selection`): their rows, and what the bar shows. */
export type Select =
  | { on: false }
  | { on: true; rows: number[]; label: string; any: boolean; all: boolean; allLiked: boolean; own: boolean; download: boolean };

/** Songs as a list shows them, found and sorted: an album's or playlist's, or a Library
 * tab's (History, Uploads). */
export type SongsData = Pick<ListData, 'tracks' | 'shown' | 'sorted' | 'find' | 'sort' | 'select' | 'movable' | 'complete' | 'receiving' | 'isAlbum' | 'days'>;

/** The list's Play: pause or go on while it's what plays; else all of it from the top, in
 * the order it's sorted (`play_pill`, `play_all`). */
export function PlayPill({ target, tracks, sorted }: { target: Target; tracks: Track[]; sorted?: number[] | null }) {
  const active = useActive(target);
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

/** One of a list's tools, as a chip of YouTube Music's: 32 tall with small corners. */
function Tool({ label, on, drop, onPress }: { label: string; on?: boolean; drop?: boolean; onPress(e: GestureResponderEvent): void }) {
  const t = useTheme();
  const fg = on ? t.color.onText : t.color.text;
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} accessibilityState={{ selected: !!on }} onPress={onPress}>
      {({ pressed }) => (
        <View style={{ height: 32, borderRadius: t.tokens.preset.app?.chip_radius ?? 8, paddingLeft: 10, paddingRight: drop ? 6 : 10, flexDirection: 'row', alignItems: 'center', backgroundColor: on ? t.color.text : t.glass(pressed ? 0.16 : 0.1) }}>
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: fg }]}>
            {label}
          </Text>
          {drop ? <MIcon glyph={M.DOWN} size={20} color={fg} /> : null}
        </View>
      )}
    </Pressable>
  );
}

/** Find in this list (`ListFind::show`): a chip's height, taking the rest of the line,
 * the count of what it found at its end. */
function FindBox({ find }: { find: NonNullable<ListData['find']> }) {
  const t = useTheme();
  const [text, setText] = useState(find.query);
  const set = (q: string) => {
    setText(q);
    act({ type: 'Find', query: q });
  };
  return (
    <View style={{ flex: 1, minWidth: 120, height: 32, borderRadius: t.tokens.preset.app?.chip_radius ?? 8, backgroundColor: t.glass(0.1), flexDirection: 'row', alignItems: 'center', paddingLeft: 8 }}>
      <MIcon glyph={M.SEARCH} size={18} color={t.color.textDim} />
      <TextInput
        value={text}
        onChangeText={set}
        placeholder={tr('ui-find-list')}
        placeholderTextColor={t.color.textDim}
        selectionColor={t.color.accent}
        style={[t.font('regular', 14), { flex: 1, color: t.color.text, marginLeft: 6, paddingVertical: 0 }]}
      />
      {find.count ? <Text style={[t.font('regular', 12), { color: t.color.textDim, marginHorizontal: 4 }]}>{find.count}</Text> : null}
      {text ? (
        <Pressable accessibilityLabel={tr('settings-clear')} onPress={() => set('')} hitSlop={6} style={({ pressed }) => ({ width: 32, height: 32, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.CLOSE} size={18} color={t.color.textDim} />
        </Pressable>
      ) : (
        <View style={{ width: 8 }} />
      )}
    </View>
  );
}

/** The sort and its choices, a tick on the one in use (`sort_pill`). */
function SortPill({ sort }: { sort: ListData['sort'] }) {
  if (!sort.options.length) return null;
  return (
    <Tool
      drop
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
  return <Tool on={select.on} label={tr(select.on ? 'ui-done' : 'ui-select')} onPress={() => act({ type: 'Select', on: !select.on })} />;
}

/** Find, sort and select, on one line of chips: the sort, Select, then the box. */
export function FindTools({ d }: { d: Pick<ListData, 'find' | 'sort' | 'select'> }) {
  if (!d.find && !d.sort.options.length && !d.select) return null;
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8, marginTop: 16 }}>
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
  const confirm = useRatingsOf((r) => !!r?.confirm);
  const holdMs = useRatingsOf((r) => r?.holdMs ?? 600);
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
              confirm={confirm}
              holdMs={holdMs}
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

/** A long description: two lines, and More opens all of it (`Action::Description`), with
 * Wikipedia's credit on a line of its own under it, its links opening in the browser. */
function Description({ title, text, credit }: { title: string; text: string | null; credit?: Credit }) {
  const t = useTheme();
  const [open, setOpen] = useState(false);
  return (
    <View style={{ marginTop: 9, alignItems: 'center' }}>
      {/* Two lines, as YouTube Music cuts it: a tap opens all of it. */}
      <Text numberOfLines={2} onPress={() => setOpen(true)} style={[t.font('regular', 12), { color: t.color.textDim, textAlign: 'center' }]}>
        {text ?? tr('player-more')}
      </Text>
      <Modal visible={open} transparent animationType="fade" onRequestClose={() => setOpen(false)}>
        <Pressable style={{ flex: 1, backgroundColor: t.shade(0.55), justifyContent: 'center', padding: 24 }} onPress={() => setOpen(false)}>
          <Pressable style={{ maxHeight: '80%', borderRadius: t.tokens.radius.menu, backgroundColor: t.color.menuSolid, padding: 24 }}>
            <Text style={[t.font('bold', 20), { color: t.color.text, marginBottom: 12 }]}>{title}</Text>
            <ScrollView>
              {text ? (
                <Text selectable style={[t.font('regular', 14), { color: t.color.textDim }]}>
                  {text}
                </Text>
              ) : null}
              <CreditLine credit={credit} />
            </ScrollView>
          </Pressable>
        </Pressable>
      </Modal>
    </View>
  );
}

/** The list's ⋮, at the top bar's end: what YouTube Music keeps there, and our radio. */
function moreOf(d: ListData) {
  const first = d.tracks[0];
  return (x: number, y: number) =>
    openItems(
      [
        ...(d.tracks.length
          ? [
              { glyph: 'SKIP_FORWARD', label: tr('player-play-next'), act: { type: 'QueueCollection', target: d.target, next: true } },
              { glyph: 'LIST_MUSIC', label: tr('ui-add-queue'), act: { type: 'QueueCollection', target: d.target, next: false } },
            ]
          : []),
        ...(first ? [{ glyph: 'RADIO', label: tr('ui-radio'), act: d.mix ? { type: 'Mix', track: first, mix: d.mix } : { type: 'Radio', track: first } }] : []),
        { glyph: 'LINK', label: tr('ui-share'), act: { type: 'Share', target: d.target } },
        // The desktop's Export submenu: its two formats come up as a sheet of their own.
        ...(d.export
          ? [
              {
                glyph: 'UPLOAD',
                label: tr('ui-export-playlist'),
                act: {
                  type: 'Items',
                  head: { title: tr('dialog-export-playlist'), sub: d.title },
                  items: (['csv', 'json'] as const).map((format) => ({
                    glyph: 'UPLOAD',
                    label: tr(format === 'csv' ? 'dialog-export-csv' : 'dialog-export-json'),
                    act: { type: 'ExportPlaylist', id: d.id, title: d.title, format },
                  })),
                },
              },
            ]
          : []),
        ...(d.keep ? [d.keep] : []),
        ...(d.hide ? [d.hide] : []),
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
      { title: d.title, sub: d.byline },
    );
}

/** Play, afloat over the songs' corner once the header's own has scrolled away (YouTube
 * Music's). */
function FloatingPlay({ d, from }: { d: ListData; from: number }) {
  const past = useScrolledPast(from);
  const active = useActive(d.target);
  if (!past || !d.tracks.length) return null;
  return (
    <View style={{ position: 'absolute', right: GUTTER, bottom: 16, borderRadius: 28, elevation: 6 }}>
      <PlayButton
        radius={28}
        playing={active === true}
        buffering={false}
        onPress={() => {
          if (active != null) act({ type: 'TogglePlay' });
          else if (d.sorted) act({ type: 'PlayFound', tracks: d.sorted.map((i) => d.tracks[i]), index: 0 });
          else act({ type: 'Play', tracks: d.tracks, index: 0 });
        }}
      />
    </View>
  );
}

function Header({ d }: { d: ListData }) {
  const t = useTheme();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const app = t.tokens.preset.app ?? {};
  const first = d.tracks[0];
  // The cover from edge to edge and up under the top bar, fading into the page; the
  // title in the middle over its foot, who it's by under it, then round buttons with
  // the big Play at their right: YouTube Music's list, to the point.
  const side = Math.min(width, Math.max(240, height * 0.55));
  const bg = colorOf(t.color.bg);
  const wash = (a: number) => `rgba(${bg[0]},${bg[1]},${bg[2]},${a})`;
  const active = useActive(d.target);
  // An album's cover opens big (`Action::PreviewAlbumCover`).
  const [preview, setPreview] = useState(false);
  const previews = d.isAlbum && d.thumbs.length > 0;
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
        {previews ? (
          <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-preview-album-cover')} onPress={() => setPreview(true)}>
            <Cover thumbs={d.thumbs} side={side} radius={0} />
          </Pressable>
        ) : (
          <Cover thumbs={d.thumbs} side={side} radius={0} />
        )}
        {previews ? <CoverPreview thumbs={d.thumbs} open={preview} onClose={() => setPreview(false)} /> : null}
        <LinearGradient pointerEvents="none" colors={[wash(0.5), wash(0)]} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: insets.top + TOP_H + 36 }} />
        <LinearGradient pointerEvents="none" colors={[wash(0), wash(0.6), wash(1)]} locations={[0, 0.72, 1]} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: side * 0.38 }} />
      </View>
      <View style={{ marginTop: -16, alignItems: 'center' }}>
        <Text numberOfLines={2} style={[t.font(app.header_title_weight ?? 'bold', titlePx), { color: t.color.text, textAlign: 'center' }]}>
          {d.title}
        </Text>
        {d.description || d.credit?.length ? <Description title={d.title} text={d.description} credit={d.credit} /> : null}
        <View style={{ minHeight: 26, marginTop: 8, justifyContent: 'center' }}>
          <Linked text={about ? `${d.byline} • ${about}` : d.byline} links={d.artists} style={{ ...t.font('regular', 14), textAlign: 'center' }} color={t.color.textDim} linkColor={t.color.text} lines={2} />
        </View>
        {d.synced ? <SyncedTag tag={d.synced} /> : null}
      </View>
      <View style={{ height: 16 }} />
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        {d.download ? <RoundButton glyph={(I as Record<string, string>)[d.download.glyph] ?? I.DOWNLOAD} label={d.download.label} onPress={() => d.download?.act && act(d.download.act)} /> : null}
        {d.save ? <RoundButton symbol glyph={d.save.saved ? M.LIBRARY_ADDED : M.LIBRARY_ADD} label={d.save.label} onPress={() => d.save && act(d.save.act)} /> : null}
        {d.own ? (
          <RoundButton symbol glyph={M.EDIT} label={tr('ui-edit')} onPress={() => act({ type: 'EditPlaylist' })} />
        ) : first ? (
          <RoundButton glyph={I.RADIO} label={tr('ui-radio')} onPress={() => act(d.mix ? { type: 'Mix', track: first, mix: d.mix } : { type: 'Radio', track: first })} />
        ) : null}
        <RoundButton symbol glyph={M.SHARE} label={tr('ui-share')} onPress={() => act({ type: 'Share', target: d.target })} />
        <View style={{ flex: 1 }} />
        {d.tracks.length && !d.isAlbum ? (
          <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-shuffle')} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
            <Icon glyph={I.SHUFFLE} size={22} />
          </Pressable>
        ) : null}
        <PlayButton radius={28} playing={active === true} buffering={false} onPress={play} />
      </View>
      {/* Played partway and left for something else: on from the song it got to, which the
          line beside it names (`pages::collection`'s Resume). */}
      {d.resume ? <ResumeLine resume={d.resume} tracks={d.tracks} /> : null}
      {/* A download under way says how far it is. */}
      {d.download && d.download.glyph !== 'DOWNLOAD' ? <Text style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 8 }]}>{d.download.label}</Text> : null}
      <FindTools d={d} />
      <View style={{ height: 16 }} />
    </View>
  );
}

/** Resume, and the song it goes on from. */
function ResumeLine({ resume, tracks }: { resume: NonNullable<ListData['resume']>; tracks: Track[] }) {
  const t = useTheme();
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12, marginTop: 16 }}>
      <Pill label={resume.label} glyph={I.HISTORY} onPress={() => act({ type: 'Play', tracks, index: resume.index })} />
      <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, flex: 1 }]}>
        {resume.from}
      </Text>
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
  // The same list as long as the songs are the same ones: the rows drawn stay as they are.
  const shown = useMemo(() => d.shown ?? d.tracks.map((_, i) => i), [d.shown, d.tracks]);
  const sel = d.select?.on ? d.select : null;
  const picked = useMemo(() => (sel ? new Set(sel.rows) : null), [sel]);
  // A row is 64 tall with nothing between it and the next (SongRow).
  const rowH = 64;
  const insets = useInsets();
  // Your own playlist's rows, by their grips, as shown (`list`, `movable`); a gap past the
  // last row on show is the end of the whole list.
  const list = useRef<FlatList<number>>(null);
  const box = useRef<ComponentRef<typeof View>>(null);
  const drag = useRowDrag({ list, box }, shown.length, rowH, (from, gap) => {
    const i = shown[from];
    if (d.tracks[i]) act({ type: 'PlaylistMove', from: i, gap: shown[gap] ?? d.tracks.length, id: d.tracks[i].id });
  });
  const movable = !!d.movable && !sel;
  const days = useMemo(() => (!d.shown && d.days?.length ? new Map(d.days.map((day) => [day.at, day.label])) : null), [d.shown, d.days]);
  // The rows are handed the same functions however often the list is drawn (a drag going
  // over them, a song starting): only those that changed are drawn again.
  const { tracks, shown: found, isAlbum } = d;
  const picking = !!sel;
  const press = useCallback(
    (k: number) => {
      const i = shown[k];
      if (picking) act({ type: 'SelectRow', row: i });
      else if (found) act({ type: 'PlayFound', tracks: found.map((j) => tracks[j]), index: k });
      else act({ type: 'Play', tracks, index: i });
    },
    [picking, shown, found, tracks],
  );
  const { at, grip } = drag;
  const row = useCallback(
    ({ item: i, index: k }: { item: number; index: number }) => (
      <Arrive seq={k} rise={10}>
        {days?.has(i) ? (
          <Text accessibilityRole="header" style={[t.font('bold', 22), { color: t.color.text, lineHeight: 29, marginTop: k ? 36 : 14, marginBottom: 14 }]}>
            {days.get(i)}
          </Text>
        ) : null}
        <SongRow
          track={tracks[i]}
          at={k}
          numbered={isAlbum}
          row={i}
          picked={picked ? picked.has(i) : undefined}
          grip={movable ? grip : undefined}
          lifted={at?.from === k}
          line={lineAt(at, k, shown.length)}
          onPress={press}
        />
      </Arrive>
    ),
    [t, days, tracks, isAlbum, picked, movable, grip, at, shown, press],
  );
  return (
    <View ref={box} style={{ flex: 1 }}>
    <ArriveGroup style={{ flex: 1 }}>
    <FlatList
      ref={list}
      data={shown}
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
      windowSize={dragWindow(at, 11)}
      renderItem={row}
    />
    </ArriveGroup>
    <Carried drag={drag} track={drag.at ? d.tracks[shown[drag.at.from]] : undefined} height={rowH} inset={GUTTER} />
    {sel ? <SelectionBar s={sel} /> : null}
    </View>
  );
}

export function Collection({ page }: { page: Page }) {
  const t = useTheme();
  const view = useContent<ListData>(page);
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const d = view.data;
  // The top bar takes the title once the one under the cover has gone under it.
  const at = Math.min(width, Math.max(240, height * 0.55)) - insets.top - TOP_H;
  // Its ⋮ lists what the list is now: told again as the list changes, without the bar
  // forgetting how far the page has scrolled, which leaving the page does.
  useEffect(() => {
    if (d) setTopHero({ title: d.title, at, more: moreOf(d) });
  }, [d, at]);
  useEffect(() => () => setTopHero(null), []);
  if (!d)
    return (
      <View style={{ paddingHorizontal: GUTTER, paddingTop: insets.top + TOP_H }}>
        <Placeholder state={view.state} rows={1} card={232} />
      </View>
    );
  return (
    <View style={{ flex: 1 }}>
      <TrackList hero d={d} header={<Header d={d} />} footer={
          d.complete && !d.tracks.length ? (
            <Note text={tr('nav-empty')} top={20} />
          ) : d.isAlbum && d.complete && d.stats ? (
            // How many songs and how long, under an album's last one (YouTube Music's).
            <Text style={[t.font('regular', 14), { color: t.color.textDim, textAlign: 'center', marginTop: 24, marginBottom: 8 }]}>{d.stats}</Text>
          ) : null
        }
      />
      <FloatingPlay d={d} from={at + 190} />
    </View>
  );
}
