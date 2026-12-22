// The Spotify transfer (`ui::transfer`), as a narrow window lays it out: the playlists kept
// in sync, then pick what to copy (one or several), the transfer running with its song
// list, the review of doubtful songs one at a time, then what was done. What each shows is
// the core's (mobile/rust/src/transfer_view.rs).
import { memo, useState, type ReactNode } from 'react';
import { ActivityIndicator, Pressable, ScrollView, Text, TextInput, View } from 'react-native';
import { tr, transferAct, useTransfer, type MenuItem, type Thumb } from '../core';
import { colorOf, css, onFill, useTheme, withAlpha } from '../theme';
import { LaterList, PageScrollProvider, ScrollPart, usePageScroll } from '../ui/arrive';
import { CookieSheet, type CookieSpec } from '../ui/CookieSheet';
import { Cover } from '../ui/Cover';
import { Chip, IconButton, Pill } from '../ui/controls';
import { I, Icon } from '../ui/icon';
import { openItems } from '../ui/Menu';
import { Shape } from '../ui/Rating';
import { Toggle } from '../ui/settingControls';
import { SpotifyBadge } from '../ui/SpotifyBadge';
import { useTopTitle } from '../ui/TopBar';
import { PageScroll } from './common';
import { Divider, SettingRow } from './Settings';

/** Liked Songs' square. */
const LIKED = 'rgb(80,56,200)';

/** Liked Songs' cover: a purple square with a white heart. */
function LikedCover({ side, heart, radius }: { side: number; heart: number; radius: number }) {
  return (
    <View style={{ width: side, height: side, borderRadius: radius, backgroundColor: LIKED, alignItems: 'center', justifyContent: 'center' }}>
      <Shape kind="heartFill" size={heart} color="#ffffff" />
    </View>
  );
}

/** A card of Settings (`settings_card`). */
function Card({ children, pad = 14 }: { children: ReactNode; pad?: number }) {
  const t = useTheme();
  return (
    <View
      style={{
        backgroundColor: t.glassPanel(0.06),
        borderWidth: 1,
        borderColor: t.glassPanel(0.05),
        borderRadius: Math.min(32, Math.max(0, t.tokens.radius.panel)),
        paddingHorizontal: 20,
        paddingVertical: pad,
      }}
    >
      {children}
    </View>
  );
}

function Dim({ text, center }: { text: string; center?: boolean }) {
  const t = useTheme();
  return <Text style={[t.font('regular', 13), { color: t.color.textDim, textAlign: center ? 'center' : 'left' }]}>{text}</Text>;
}

/** A numbered step's heading, in capitals (`small_caps`). */
function Caps({ text }: { text: string }) {
  const t = useTheme();
  return <Text style={[t.font('bold', 11.5), { color: t.color.textFaint, marginBottom: 8 }]}>{text}</Text>;
}

function Title({ text, size = 28 }: { text: string; size?: number }) {
  const t = useTheme();
  return <Text style={[t.font('bold', size), { color: t.color.text, marginTop: 4 }]}>{text}</Text>;
}

/** The page's main button: 50 tall, in the accent (`big_button`). */
function BigButton({ label, enabled = true, onPress }: { label: string; enabled?: boolean; onPress(): void }) {
  const t = useTheme();
  const fg = enabled ? css(onFill(colorOf(t.color.accent))) : t.color.textFaint;
  return (
    <Pressable onPress={onPress} disabled={!enabled} accessibilityRole="button" accessibilityLabel={label}>
      {({ pressed }) => (
        <View style={{ height: 50, borderRadius: 25, paddingHorizontal: 20, alignItems: 'center', justifyContent: 'center', backgroundColor: enabled ? t.color.accent : t.glass(0.1), opacity: pressed ? 0.85 : 1 }}>
          <Text numberOfLines={1} style={[t.font('bold', 16), { color: fg }]}>
            {label}
          </Text>
        </View>
      )}
    </Pressable>
  );
}

/** A choice's ring, filled when on (`radio`). */
function Radio({ on }: { on: boolean }) {
  const t = useTheme();
  return (
    <View style={{ width: 20, height: 20, borderRadius: 10, borderWidth: 2, borderColor: on ? t.color.accent : t.glass(0.35), alignItems: 'center', justifyContent: 'center' }}>
      {on ? <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: t.color.accent }} /> : null}
    </View>
  );
}

/** One of several to pick: a square, filled and ticked when picked (`checkbox`). */
function Check({ on }: { on: boolean }) {
  const t = useTheme();
  return (
    <View style={{ width: 20, height: 20, borderRadius: 5, borderWidth: 2, borderColor: on ? t.color.accent : t.glass(0.35), backgroundColor: on ? t.color.accent : 'transparent', alignItems: 'center', justifyContent: 'center' }}>
      {on ? <Icon glyph={I.CHECK} size={13} color={css(onFill(colorOf(t.color.accent)))} /> : null}
    </View>
  );
}

/** A text box (the link, the playlist's name): typed into the core as it changes. */
function Field({ value, hint, onChange }: { value: string; hint: string; onChange(v: string): void }) {
  const t = useTheme();
  const [focus, setFocus] = useState(false);
  return (
    <TextInput
      defaultValue={value}
      onChangeText={onChange}
      onFocus={() => setFocus(true)}
      onBlur={() => setFocus(false)}
      autoCapitalize="none"
      autoCorrect={false}
      placeholder={hint}
      placeholderTextColor={t.color.textFaint}
      selectionColor={t.color.accent}
      style={[
        t.font('regular', 14),
        { height: 42, borderRadius: t.corner(10), paddingHorizontal: 14, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(focus ? 0.11 : 0.08), borderWidth: 1, borderColor: t.glass(focus ? 0.24 : 0.06) },
      ]}
    />
  );
}

function Busy({ text }: { text: string }) {
  const t = useTheme();
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 10, minHeight: 28 }}>
      <ActivityIndicator color={t.color.textDim} size="small" />
      <Dim text={text} />
    </View>
  );
}

/** A tile of counts (`stat_row`); two to a line on a phone. */
function Stats({ stats }: { stats: { value: string; label: string; ring: boolean }[] }) {
  const t = useTheme();
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 12, marginTop: 14 }}>
      {stats.map((s, i) => (
        <View key={i} style={{ flexGrow: 1, flexBasis: 130, height: 66, borderRadius: t.corner(12), backgroundColor: t.glassPanel(0.06), borderWidth: s.ring ? 1.5 : 0, borderColor: t.color.accent, paddingHorizontal: 16, paddingTop: 10 }}>
          <Text style={[t.font('bold', 22), { color: t.color.text }]}>{s.value}</Text>
          <Text numberOfLines={1} style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 2 }]}>
            {s.label}
          </Text>
        </View>
      ))}
    </View>
  );
}

function Bar({ frac, h }: { frac: number; h: number }) {
  const t = useTheme();
  return (
    <View style={{ height: h, borderRadius: h / 2, backgroundColor: t.glass(0.12), overflow: 'hidden' }}>
      <View style={{ width: `${Math.round(frac * 1000) / 10}%`, height: h, borderRadius: h / 2, backgroundColor: t.color.accent }} />
    </View>
  );
}

/** A small capitals tag ("VIDEO", "CURRENT PICK"). */
function Tag({ text, fill }: { text: string; fill: string }) {
  const t = useTheme();
  return (
    <View style={{ height: 20, paddingHorizontal: 7, borderRadius: t.corner(5), backgroundColor: fill, justifyContent: 'center' }}>
      <Text numberOfLines={1} style={[t.font('bold', 10.5), { color: t.color.text }]}>
        {text}
      </Text>
    </View>
  );
}

/** A cover that plays its song when tapped, the play triangle over it while pressed. */
function PlayCover({ thumbs, side, label, onPress }: { thumbs: Thumb[]; side: number; label: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable onPress={onPress} accessibilityRole="button" accessibilityLabel={label} hitSlop={4}>
      {({ pressed }) => (
        <View>
          <Cover thumbs={thumbs} side={side} radius={t.tokens.radius.thumb} />
          {pressed ? (
            <View style={{ position: 'absolute', left: 0, top: 0, width: side, height: side, borderRadius: t.tokens.radius.thumb, backgroundColor: t.shade(0.45), alignItems: 'center', justifyContent: 'center' }}>
              <Icon glyph={I.PLAY} size={14} color="#ffffff" />
            </View>
          ) : null}
        </View>
      )}
    </Pressable>
  );
}

export function Transfer() {
  const v = useTransfer();
  // The top bar names the page beside its way back, where the desktop has a breadcrumb.
  useTopTitle(tr('transfer-title'));
  if (!v) return null;
  switch (v.kind) {
    case 'running':
      return <Running v={v} />;
    case 'review':
      return <Review v={v} />;
    case 'done':
      return <Done v={v} />;
    case 'failed':
      return <Failed v={v} />;
    default:
      return <Setup v={v} />;
  }
}

// ---------------------------------------------------------------- 1. pick what to copy

type Entry = { key: string; name: string; meta: string; thumbs: Thumb[]; liked: boolean; selected: boolean };

/** A playlist to copy: the library's are ticked, one or several (`multiple`); the pasted
 * link's is the one choice in their place. */
const SourceRow = memo(function SourceRow({ e, multiple }: { e: Entry; multiple?: boolean }) {
  const t = useTheme();
  return (
    <Pressable
      onPress={() => transferAct(multiple ? { type: 'Pick', key: e.key } : { type: 'PickLink' })}
      accessibilityRole={multiple ? 'checkbox' : 'radio'}
      accessibilityState={multiple ? { checked: e.selected } : { selected: e.selected }}
      accessibilityLabel={e.name}
    >
      {({ pressed }) => (
        <View
          style={{
            height: 64,
            borderRadius: t.corner(12),
            backgroundColor: t.glass(0.04 * (pressed ? 1 : 0) + 0.06 * (e.selected ? 1 : 0)),
            borderWidth: 1.5,
            borderColor: e.selected ? t.color.accent : 'transparent',
            flexDirection: 'row',
            alignItems: 'center',
            paddingLeft: 10,
            paddingRight: 12,
            marginBottom: 4,
          }}
        >
          {e.liked ? <LikedCover side={48} heart={22} radius={t.corner(8)} /> : <Cover thumbs={e.thumbs} side={48} radius={t.corner(8)} />}
          <View style={{ flex: 1, marginLeft: 14, marginRight: 10 }}>
            <Text numberOfLines={1} style={[t.font('semibold', 15), { color: t.color.text }]}>
              {e.name}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>
              {e.meta}
            </Text>
          </View>
          {multiple ? <Check on={e.selected} /> : <Radio on={e.selected} />}
        </View>
      )}
    </Pressable>
  );
});

/** How far apart two of the playlists to copy are. */
const SOURCE_ROW = 68;

/** The playlists to copy: five rows show at a time; the rest scroll, so a big library
 * doesn't stretch the page. While they scroll, rows stop short of the scroll bar, so it
 * doesn't lie over their ticks. */
function Sources({ entries }: { entries: Entry[] }) {
  const { scroll, onScroll, onLayout } = usePageScroll();
  return (
    <ScrollView nestedScrollEnabled onLayout={onLayout} onScroll={onScroll} scrollEventThrottle={32} style={{ maxHeight: SOURCE_ROW * 5 - 4 }} contentContainerStyle={{ paddingRight: entries.length > 5 ? 8 : 0 }}>
      <PageScrollProvider scroll={scroll}>
        <LaterList count={entries.length} per={8} height={(from, to) => (to - from) * SOURCE_ROW} block={(from, to) => entries.slice(from, to).map((e) => <SourceRow key={e.key} e={e} multiple />)} />
      </PageScrollProvider>
    </ScrollView>
  );
}

type AccountRow = {
  title: string;
  desc: string;
  pill: { label: string; primary: boolean; act: string } | null;
  busy: string | null;
  /** Signed out: signing in with the sp_dc cookie instead, pasted in a sheet. */
  cookies: (CookieSpec & { desc: string; label: string }) | null;
};

function Account({ row }: { row: AccountRow }) {
  const t = useTheme();
  const [pasting, setPasting] = useState(false);
  return (
    <>
      <SettingRow title={row.title} desc={row.desc}>
        {row.pill ? <Pill label={row.pill.label} primary={row.pill.primary} onPress={() => transferAct({ type: 'Account', act: row.pill!.act })} /> : <ActivityIndicator color={t.color.text} />}
      </SettingRow>
      {row.busy ? <Dim text={row.busy} /> : null}
      {row.cookies ? (
        <>
          <Divider />
          <SettingRow title={row.cookies.title} desc={row.cookies.desc} onPress={() => setPasting(true)}>
            <Pill label={row.cookies.label} onPress={() => setPasting(true)} />
          </SettingRow>
          <CookieSheet spec={row.cookies} open={pasting} onClose={() => setPasting(false)} onSubmit={(text) => transferAct({ type: 'Cookie', text })} />
        </>
      ) : null}
    </>
  );
}

// ------------------------------------------------------------- synced playlists

type SyncedRow = {
  key: string;
  name: string;
  thumbs: Thumb[];
  liked: boolean;
  status: string;
  tone: 'plain' | 'needsYou' | 'wrong';
  busy: boolean;
  need: { label: string; primary: boolean; act: object } | null;
  menu: MenuItem[];
};

/** A playlist kept in sync (`synced`): its cover, name and how it stands (in the accent
 * when it needs you), the one thing it needs done under that, and its menu at the end. */
function SyncedLine({ r, more }: { r: SyncedRow; more: string }) {
  const t = useTheme();
  const tone = r.tone === 'needsYou' ? t.color.accent : r.tone === 'wrong' ? t.color.text : t.color.textDim;
  return (
    <View style={{ paddingVertical: 8 }}>
      <View style={{ flexDirection: 'row', alignItems: 'center' }}>
        {r.liked ? <LikedCover side={44} heart={20} radius={t.corner(8)} /> : <Cover thumbs={r.thumbs} side={44} radius={t.corner(8)} />}
        <View style={{ flex: 1, marginLeft: 14, marginRight: 4 }}>
          <Text numberOfLines={1} style={[t.font('semibold', 15), { color: t.color.text }]}>
            {r.name}
          </Text>
          <Text numberOfLines={2} style={[t.font(r.tone === 'plain' ? 'regular' : 'semibold', 13), { color: tone, marginTop: 2 }]}>
            {r.status}
          </Text>
        </View>
        {r.busy ? <ActivityIndicator color={t.color.textDim} size="small" style={{ marginRight: 4 }} /> : null}
        <IconButton glyph={I.ELLIPSIS_VERTICAL} size={20} label={more} onPress={(e) => openItems(r.menu, e.nativeEvent.pageX, e.nativeEvent.pageY, { title: r.name, sub: r.status }, transferAct)} />
      </View>
      {r.need ? (
        <View style={{ flexDirection: 'row', marginLeft: 58, marginTop: 8 }}>
          <Pill label={r.need.label} primary={r.need.primary} onPress={() => transferAct(r.need!.act)} />
        </View>
      ) : null}
    </View>
  );
}

function Setup({ v }: { v: any }) {
  const t = useTheme();
  const gap = 18;
  return (
    <PageScroll>
      <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 16, marginTop: 12 }}>
        <SpotifyBadge size={40} />
        <View style={{ flex: 1 }}>
          <Dim text={v.intro} />
        </View>
      </View>
      <View style={{ height: gap }} />
      {v.youtube ? (
        <Card pad={6}>
          <SettingRow title={v.youtube.title} desc={v.youtube.desc}>
            <Pill label={v.youtube.button} primary onPress={() => transferAct({ type: 'GoSettings' })} />
          </SettingRow>
        </Card>
      ) : (
        <>
          {v.resume ? (
            <>
              <Card pad={6}>
                <SettingRow title={v.resume.title} desc={v.resume.desc}>
                  <View style={{ flexDirection: 'row', columnGap: 8 }}>
                    <Pill label={v.resume.discard} onPress={() => transferAct({ type: 'Discard' })} />
                    <Pill label={v.resume.resume} primary onPress={() => transferAct({ type: 'Resume' })} />
                  </View>
                </SettingRow>
              </Card>
              <View style={{ height: gap }} />
            </>
          ) : null}
          {v.synced ? (
            <>
              <Card>
                <Caps text={v.synced.heading} />
                {v.synced.rows.map((r: SyncedRow) => (
                  <SyncedLine key={r.key} r={r} more={v.synced.more} />
                ))}
              </Card>
              <View style={{ height: gap }} />
            </>
          ) : null}
          <Card>
            <Caps text={v.what.heading} />
            {v.what.state === 'list' ? (
              <Sources entries={v.what.entries} />
            ) : v.what.state === 'loading' ? (
              <Busy text={v.what.text} />
            ) : (
              <Dim text={v.what.text} />
            )}
            <View style={{ height: 14 }} />
            <Dim text={v.what.paste} />
            <View style={{ height: 6 }} />
            <Field value={v.what.link} hint={v.what.hint} onChange={(text) => transferAct({ type: 'Link', text })} />
            {v.what.lookup ? <View style={{ height: 8 }} /> : null}
            {v.what.lookup?.state === 'loading' ? <Busy text={v.what.lookup.text} /> : null}
            {v.what.lookup?.state === 'error' ? <Text style={[t.font('regular', 13), { color: '#ff3048' }]}>{v.what.lookup.text}</Text> : null}
            {v.what.lookup?.state === 'found' ? <SourceRow e={v.what.lookup.entry} /> : null}
          </Card>
          <View style={{ height: gap }} />
          <Card>
            <Caps text={v.account.heading} />
            <Account row={v.account.row} />
          </Card>
          <View style={{ height: gap }} />
          <Card>
            <Caps text={v.dest.heading} />
            {v.dest.batch ? <Dim text={v.dest.batch} /> : null}
            {v.dest.options.map((o: { toLiked: boolean; title: string; desc: string; on: boolean }) => (
              <Pressable key={String(o.toLiked)} onPress={() => transferAct({ type: 'ToLiked', on: o.toLiked })} accessibilityRole="radio" accessibilityState={{ selected: o.on }} accessibilityLabel={o.title}>
                {({ pressed }) => (
                  <View style={{ minHeight: 62, borderRadius: t.corner(10), backgroundColor: t.glass(0.03 * (pressed ? 1 : 0) + 0.05 * (o.on ? 1 : 0)), flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8, paddingVertical: 10 }}>
                    <Radio on={o.on} />
                    <View style={{ flex: 1, marginLeft: 10 }}>
                      <Text style={[t.font('semibold', 14.5), { color: t.color.text }]}>{o.title}</Text>
                      <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 2 }]}>{o.desc}</Text>
                    </View>
                  </View>
                )}
              </Pressable>
            ))}
            {v.dest.name ? (
              <>
                {v.dest.options.length ? <View style={{ height: 10 }} /> : null}
                <Dim text={v.dest.name.label} />
                <View style={{ height: 6 }} />
                {/* A new box once the name follows another playlist, so it shows it. */}
                <Field key={v.dest.name.for ?? 'none'} value={v.dest.name.value} hint={v.dest.name.hint} onChange={(text) => transferAct({ type: 'Name', text })} />
                <View style={{ height: 10 }} />
                <Dim text={v.dest.name.note} />
              </>
            ) : null}
            {/* Keep what's made in sync with Spotify afterwards (`keep_synced_row`). */}
            <View style={{ height: 12 }} />
            <Divider />
            <SettingRow title={v.dest.keep.title} desc={v.dest.keep.desc} onPress={() => transferAct({ type: 'KeepSynced', on: !v.dest.keep.on })}>
              <Toggle on={v.dest.keep.on} label={v.dest.keep.title} onChange={(on) => transferAct({ type: 'KeepSynced', on })} />
            </SettingRow>
          </Card>
          <View style={{ height: gap }} />
          <BigButton label={v.start.label} enabled={v.start.ready} onPress={() => transferAct({ type: 'Start' })} />
          <View style={{ height: 8 }} />
          <Dim text={v.start.estimate} center />
        </>
      )}
    </PageScroll>
  );
}

// ------------------------------------------------------------------- 2. running

type SongRowData = {
  i: number;
  n: string;
  name: string;
  artist: string;
  thumbs: Thumb[];
  status: string;
  tone: 'pending' | 'found' | 'unsure' | 'missing';
  match: { title: string; meta: string; thumbs: Thumb[] } | null;
  noResult: string | null;
};

/** A song of the list (`song_row`): the Spotify song, then what it matched on YouTube Music. */
const SongLine = memo(function SongLine({ r }: { r: SongRowData }) {
  const t = useTheme();
  const dot = r.tone === 'pending' ? t.glass(0.2) : r.tone === 'found' ? t.color.text : r.tone === 'unsure' ? t.color.accent : t.color.textFaint;
  const fg = r.tone === 'found' ? t.color.text : r.tone === 'unsure' ? t.color.accent : t.color.textDim;
  return (
    <View style={{ paddingVertical: 8 }}>
      <View style={{ flexDirection: 'row', alignItems: 'center' }}>
        <Text style={[t.font('regular', 12.5), { color: t.color.textFaint, width: 36 }]}>{r.n}</Text>
        <Cover thumbs={r.thumbs} side={38} radius={t.tokens.radius.thumb} />
        <View style={{ flex: 1, marginLeft: 10, marginRight: 8 }}>
          <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: t.color.text }]}>
            {r.name}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 2 }]}>
            {r.artist}
          </Text>
        </View>
        <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: dot, marginRight: 8 }} />
        <Text numberOfLines={1} style={[t.font('semibold', 13), { color: fg, maxWidth: 120 }]}>
          {r.status}
        </Text>
      </View>
      {r.match || r.noResult ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 6, paddingLeft: 36 }}>
          <Icon glyph={I.CHEVRON_RIGHT} size={16} color={t.color.textFaint} style={{ width: 20 }} />
          {r.match ? (
            <>
              <PlayCover thumbs={r.match.thumbs} side={38} label={r.match.title} onPress={() => transferAct({ type: 'PlayMatch', i: r.i })} />
              <View style={{ flex: 1, marginLeft: 10 }}>
                <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: t.color.text }]}>
                  {r.match.title}
                </Text>
                <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 2 }]}>
                  {r.match.meta}
                </Text>
              </View>
            </>
          ) : (
            <Text style={[t.font('regular', 13), { color: t.color.textFaint }]}>{r.noResult}</Text>
          )}
        </View>
      ) : null}
    </View>
  );
});

/** How tall a song's line is (`SongLine`): its cover, and what it matched under it. */
const lineH = (r: SongRowData) => 54 + (r.match ? 44 : r.noResult ? 23 : 0);

function Running({ v }: { v: any }) {
  const t = useTheme();
  const rows: SongRowData[] = v.rows;
  return (
    <PageScroll onNearEnd={() => v.more && transferAct({ type: 'More' })}>
      <View style={{ height: 8 }} />
      <Title text={v.title} />
      <View style={{ height: 2 }} />
      <Dim text={v.sub} />
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8, marginTop: 14 }}>
        {v.check ? (
          <View style={{ flexGrow: 1 }}>
            <BigButton label={v.check} onPress={() => transferAct({ type: 'Check' })} />
          </View>
        ) : (
          <Pill label={v.pause} onPress={() => transferAct({ type: 'Pause' })} />
        )}
        <Pill label={v.cancel} onPress={() => transferAct({ type: 'Cancel' })} />
      </View>
      {v.pending ? (
        <View style={{ marginTop: 12 }}>
          <Dim text={v.pending} />
        </View>
      ) : null}
      <View style={{ height: 16 }} />
      <Card pad={16}>
        <View style={{ flexDirection: 'row', alignItems: 'baseline', flexWrap: 'wrap', columnGap: 6 }}>
          <Text style={[t.font('bold', 34), { color: t.color.text }]}>{v.big}</Text>
          <Text style={[t.font('regular', 15), { color: t.color.textDim, flexShrink: 1 }]}>{v.of}</Text>
        </View>
        {v.eta ? <Dim text={v.eta} /> : null}
        <View style={{ height: 10 }} />
        <Bar frac={v.frac} h={8} />
        <View style={{ height: 12 }} />
        <Text style={{ flexWrap: 'wrap' }}>
          {v.steps.map((s: { label: string; state: 'done' | 'now' | 'later' }, i: number) => (
            <Text key={i}>
              {i > 0 ? <Text style={[t.font('regular', 13), { color: t.color.textFaint }]}>{'  —  '}</Text> : null}
              <Text style={[t.font(s.state === 'now' ? 'semibold' : 'regular', 13), { color: s.state === 'later' ? t.color.textDim : t.color.text }]}>{s.state === 'done' ? `✓ ${s.label}` : s.label}</Text>
            </Text>
          ))}
        </Text>
      </Card>
      <Stats stats={v.stats} />
      {v.tabs ? (
        <>
          <View style={{ height: 16 }} />
          <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={{ columnGap: 8 }}>
            {v.tabs.map((tab: { id: string; label: string; on: boolean }) => (
              <Chip key={tab.id} label={tab.label} selected={tab.on} onPress={() => transferAct({ type: 'Tab', id: tab.id })} />
            ))}
          </ScrollView>
          <View style={{ height: 10 }} />
          <ScrollPart style={{ backgroundColor: t.glassPanel(0.04), borderRadius: Math.min(32, Math.max(0, t.tokens.radius.panel)), paddingHorizontal: 10, paddingVertical: 8 }}>
            <View style={{ flexDirection: 'row', paddingVertical: 6 }}>
              <Text style={[t.font('bold', 11), { color: t.color.textFaint, width: 36 }]}>#</Text>
              <Text style={[t.font('bold', 11), { color: t.color.textFaint, flex: 1 }]}>{`${v.header[0]}  ›  ${v.header[1]}`}</Text>
              <Text style={[t.font('bold', 11), { color: t.color.textFaint }]}>{v.header[2]}</Text>
            </View>
            {rows.length ? (
              <LaterList
                count={rows.length}
                per={12}
                height={(from, to) => rows.slice(from, to).reduce((h, r) => h + lineH(r), 0)}
                block={(from, to) => rows.slice(from, to).map((r) => <SongLine key={r.i} r={r} />)}
              />
            ) : (
              <Text style={[t.font('regular', 13), { color: t.color.textDim, paddingVertical: 10 }]}>{v.empty}</Text>
            )}
            {v.more ? <ActivityIndicator color={t.color.textDim} style={{ marginVertical: 10 }} /> : null}
          </ScrollPart>
        </>
      ) : null}
    </PageScroll>
  );
}

// -------------------------------------------------------------------- 3. review

type Candidate = { title: string; meta: string; thumbs: Thumb[]; duration: string | null; tag: string; video: boolean; current: string | null; selected: boolean };

/** One candidate (`candidate_row`): tapped, it's picked; its cover plays it. */
function CandidateRow({ c, k }: { c: Candidate; k: number | null }) {
  const t = useTheme();
  return (
    <Pressable onPress={() => k != null && transferAct({ type: 'Candidate', k })} accessibilityRole="radio" accessibilityState={{ selected: c.selected }} accessibilityLabel={c.title}>
      {({ pressed }) => (
        <View
          style={{
            minHeight: 56,
            borderRadius: t.corner(10),
            backgroundColor: t.glass(0.04 * (pressed ? 1 : 0) + 0.05 * (c.selected ? 1 : 0)),
            borderWidth: 1.5,
            borderColor: c.selected ? t.color.accent : 'transparent',
            flexDirection: 'row',
            alignItems: 'center',
            paddingLeft: 10,
            paddingRight: 10,
            paddingVertical: 6,
            marginBottom: 4,
          }}
        >
          <Radio on={c.selected} />
          <View style={{ width: 10 }} />
          <PlayCover thumbs={c.thumbs} side={40} label={c.title} onPress={() => transferAct({ type: 'PlayCandidate', k })} />
          <View style={{ flex: 1, marginLeft: 12 }}>
            <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text }]}>
              {c.title}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>
              {c.meta}
            </Text>
            <View style={{ flexDirection: 'row', columnGap: 6, marginTop: 4 }}>
              {c.current ? <Tag text={c.current} fill={css(withAlpha(colorOf(t.color.accent), 0.35))} /> : null}
              <Tag text={c.tag} fill={t.glass(c.video ? 0.16 : 0.1)} />
            </View>
          </View>
          {c.duration ? <Text style={[t.font('regular', 13), { color: t.color.textDim, marginLeft: 8 }]}>{c.duration}</Text> : null}
        </View>
      )}
    </Pressable>
  );
}

function Review({ v }: { v: any }) {
  const t = useTheme();
  return (
    <PageScroll>
      <View style={{ height: 8 }} />
      <Title text={v.title} />
      <View style={{ height: 2 }} />
      <Dim text={v.intro} />
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginTop: 12 }}>
        <Pill label={v.allSongs} glyph={I.CHEVRON_LEFT} onPress={() => transferAct({ type: 'AllSongs' })} />
        <Pill label={v.keepRest} onPress={() => transferAct({ type: 'KeepRest' })} />
      </View>
      <View style={{ height: 12 }} />
      <Bar frac={v.frac} h={6} />
      <View style={{ height: 14 }} />
      <Card pad={18}>
        <View style={{ flexDirection: 'row', columnGap: 16 }}>
          <Cover thumbs={v.thumbs} side={64} radius={t.corner(8)} />
          <View style={{ flex: 1 }}>
            <Text style={[t.font('bold', 11.5), { color: t.color.textFaint }]}>{v.head}</Text>
            <Text numberOfLines={2} style={[t.font('bold', 21), { color: t.color.text, marginTop: 2 }]}>
              {v.name}
            </Text>
            <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 10, marginTop: 2 }}>
              <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, flexShrink: 1 }]}>
                {v.artist}
              </Text>
              {v.local ? <Tag text={v.local} fill={t.glass(0.14)} /> : null}
            </View>
          </View>
        </View>
        <View style={{ height: 1, backgroundColor: t.glassPanel(0.1), marginVertical: 12 }} />
        <View style={{ flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: 8, marginBottom: 8 }}>
          <Text style={[t.font('bold', 11.5), { color: t.color.textFaint, flex: 1, minWidth: 140 }]}>{v.pickHeading}</Text>
          <Pill label={v.search} glyph={I.SEARCH} onPress={() => transferAct({ type: 'Search' })} />
        </View>
        {v.currentLabel ? <CandidateRow c={v.currentLabel} k={null} /> : null}
        {v.loading ? <Busy text={v.loading} /> : null}
        {v.none ? <Dim text={v.none} /> : null}
        {v.candidates.map((c: Candidate, k: number) => (
          <CandidateRow key={k} c={c} k={k} />
        ))}
        <View style={{ height: 12 }} />
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
          <Pill label={v.skip} onPress={() => transferAct({ type: 'Skip' })} />
          {v.previous ? <Pill label={v.previous} glyph={I.CHEVRON_LEFT} onPress={() => transferAct({ type: 'Previous' })} /> : null}
        </View>
        <View style={{ height: 10 }} />
        <BigButton label={v.main} onPress={() => transferAct({ type: 'Decide' })} />
      </Card>
    </PageScroll>
  );
}

// ---------------------------------------------------------------------- 4. done

type DoneLink = { label: string; r: number; part: number };
type MissedRow = { r: number; k: number; name: string; artist: string; thumbs: Thumb[]; why: string };

/** A result's Open buttons: its playlist (each part of it), or Liked Music. */
function Links({ links }: { links: DoneLink[] }) {
  return (
    <>
      {links.map((l) => (
        <Pill key={l.part} label={l.label} glyph={I.PLAY} primary onPress={() => transferAct({ type: 'Open', r: l.r, part: l.part })} />
      ))}
    </>
  );
}

/** About how tall one of those songs is: its three lines and the room around them. */
const MISSED_ROW = 70;

/** A result's songs not added (`done_missed`), with Copy list and a Search for each. */
function Missed({ heading, rows, copy, search }: { heading: string; rows: MissedRow[]; copy: string; search: string }) {
  const t = useTheme();
  if (!rows.length) return null;
  return (
    <ScrollPart style={{ marginTop: 20, backgroundColor: t.glassPanel(0.04), borderRadius: Math.min(32, Math.max(0, t.tokens.radius.panel)), paddingHorizontal: 16, paddingVertical: 12 }}>
      <View style={{ flexDirection: 'row', alignItems: 'center', marginBottom: 6 }}>
        <Text style={[t.font('bold', 11.5), { color: t.color.textFaint, flex: 1 }]}>{heading}</Text>
        <Pill label={copy} onPress={() => transferAct({ type: 'CopyList', r: rows[0].r })} />
      </View>
      <LaterList
        count={rows.length}
        per={12}
        height={(from, to) => (to - from) * MISSED_ROW}
        block={(from, to) =>
          rows.slice(from, to).map((m) => (
            <View key={m.k} style={{ flexDirection: 'row', alignItems: 'center', paddingVertical: 8 }}>
              <Cover thumbs={m.thumbs} side={36} radius={t.corner(4)} />
              <View style={{ flex: 1, marginLeft: 12, marginRight: 8 }}>
                <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: t.color.text }]}>
                  {m.name}
                </Text>
                <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 2 }]}>
                  {m.artist}
                </Text>
                <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 2 }]}>
                  {m.why}
                </Text>
              </View>
              <Pill label={search} glyph={I.SEARCH} onPress={() => transferAct({ type: 'SearchMissed', r: m.r, k: m.k })} />
            </View>
          ))
        }
      />
    </ScrollPart>
  );
}

function Done({ v }: { v: any }) {
  const t = useTheme();
  if (v.batch) return <BatchDone v={v} />;
  return (
    <PageScroll>
      <View style={{ height: 16 }} />
      {v.liked ? <LikedCover side={120} heart={48} radius={t.corner(10)} /> : <Cover thumbs={v.cover} side={120} radius={t.corner(10)} />}
      <View style={{ height: 14 }} />
      <Text style={[t.font('bold', 13), { color: t.color.accent }]}>{v.complete}</Text>
      <Title text={v.title} size={32} />
      <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 2 }]}>{v.line}</Text>
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginTop: 14 }}>
        <Links links={v.links} />
        <Pill label={v.another} onPress={() => transferAct({ type: 'Another' })} />
      </View>
      <View style={{ height: 6 }} />
      <Stats stats={v.stats} />
      <Missed heading={v.missedHeading} rows={v.missed} copy={v.copy} search={v.search} />
    </PageScroll>
  );
}

/** Several done one after another (`done_batch`): each one's name, what matched, its Open
 * buttons and the songs it left out. */
function BatchDone({ v }: { v: any }) {
  const t = useTheme();
  return (
    <PageScroll>
      <View style={{ height: 8 }} />
      <Title text={v.title} />
      <View style={{ flexDirection: 'row', marginTop: 12 }}>
        <Pill label={v.another} onPress={() => transferAct({ type: 'Another' })} />
      </View>
      {v.results.map((r: { name: string; counts: string; links: DoneLink[]; missedHeading: string; missed: MissedRow[] }, i: number) => (
        <ScrollPart key={i} style={{ marginTop: 22 }}>
          <Text style={[t.font('bold', 20), { color: t.color.text }]}>{r.name}</Text>
          <View style={{ height: 2 }} />
          <Dim text={r.counts} />
          <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginTop: 10 }}>
            <Links links={r.links} />
          </View>
          <Missed heading={r.missedHeading} rows={r.missed} copy={v.copy} search={v.search} />
        </ScrollPart>
      ))}
    </PageScroll>
  );
}

function Failed({ v }: { v: any }) {
  const t = useTheme();
  return (
    <PageScroll>
      <View style={{ height: 8 }} />
      <Text style={[t.font('bold', 34), { color: t.color.text, marginTop: 14 }]}>{v.title}</Text>
      <View style={{ height: 10 }} />
      <Card pad={6}>
        <SettingRow title={v.error} desc={v.text}>
          <View style={{ flexDirection: 'row', columnGap: 8 }}>
            <Pill label={v.startOver} onPress={() => transferAct({ type: 'StartOver' })} />
            {v.retry ? <Pill label={v.retry} primary onPress={() => transferAct({ type: 'Retry' })} /> : null}
          </View>
        </SettingRow>
      </Card>
    </PageScroll>
  );
}
