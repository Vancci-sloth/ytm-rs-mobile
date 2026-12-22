// The dialogs over the pages (`dialogs::show_dialog`), as the core keeps them, drawn as
// YouTube Music's: Add to playlist is a sheet up from the foot, its playlists marked where
// the song already is; the rest stand in the middle with outlined fields and two pills.
// New playlist; a question to confirm (`dialogs::confirm`: Clear cache); Song info, with
// the song's credits as they come; Edit playlist and Collaborate, from your own playlist's
// More menu. Add to playlist's marks apply on its Done, as the desktop's do; Back or a tap
// outside closes any of them, Add to playlist with its marks left unmade.
import { memo, useEffect, useRef, useState, type ReactNode } from 'react';
import { BackHandler, FlatList, Image, Pressable, ScrollView, Text, TextInput, View, useWindowDimensions } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import { act, tr, useDialog, useInsets, type Collaborate as CollabView, type Credit, type PickRow, type Thumb } from '../core';
import { useTheme } from '../theme';
import { onFill } from './controls';
import { Cover } from './Cover';
import { M, MIcon } from './icon';
import { Toggle } from './settingControls';
import { BottomSheet, useKeyboard } from './Sheet';

const close = () => act({ type: 'CloseDialog' });
const TITLES = { SongInfo: 'ui-song-info', NewPlaylist: 'ui-new-playlist', EditPlaylist: 'dialog-edit-playlist', Collaborate: 'ui-collaborate' } as const;

export function DialogLayer() {
  const t = useTheme();
  const [query, setQuery] = useState('');
  const d = useDialog(query);
  const { width } = useWindowDimensions();
  const insets = useInsets();
  const keys = useKeyboard();
  const open = d != null;
  // Closed: the next one's search starts empty.
  const [wasOpen, setWasOpen] = useState(open);
  if (wasOpen !== open) {
    setWasOpen(open);
    if (!open) setQuery('');
  }

  useEffect(() => {
    if (!open) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      close();
      return true;
    });
    return () => sub.remove();
  }, [open]);

  if (!d) return null;
  if (d.kind === 'PickPlaylist') return <PickPlaylist rows={d.rows} empty={d.empty} query={query} setQuery={setQuery} />;
  return (
    // In the middle of what the status bar and the keyboard leave.
    <View style={{ position: 'absolute', inset: 0, justifyContent: 'center', alignItems: 'center', paddingTop: insets.top, paddingBottom: Math.max(insets.bottom, keys) }}>
      <Pressable style={{ position: 'absolute', inset: 0, backgroundColor: t.shade(0.6) }} onPress={close} />
      <View style={{ width: Math.min(440, width - 64), borderRadius: 28, backgroundColor: t.color.menuSolid, padding: 24, elevation: 16 }}>
        <Text style={[t.font('bold', 20), { color: t.color.text, lineHeight: 27, marginBottom: d.kind === 'Confirm' ? 12 : 20 }]}>{d.kind === 'Confirm' ? d.title : tr(TITLES[d.kind])}</Text>
        {d.kind === 'SongInfo' ? (
          <SongInfo title={d.title} artists={d.artists} duration={d.duration} credits={d.credits} />
        ) : d.kind === 'Confirm' ? (
          <Confirm body={d.body} ok={d.ok} name={d.name} act={d.act} danger={d.danger !== false} middle={d.middle} />
        ) : d.kind === 'EditPlaylist' ? (
          <EditPlaylist title={d.title} description={d.description} thumbs={d.thumbs} picked={d.picked} removed={d.removed} />
        ) : d.kind === 'Collaborate' ? (
          <Collaborate d={d} />
        ) : (
          <NewPlaylist />
        )}
      </View>
    </View>
  );
}

/** A dialog's answer: a pill 36 tall, outlined, or filled for the one that goes ahead (red
 * where that can't be taken back). */
export function Btn({ label, name, glyph, kind, disabled, wide, grow, onPress }: { label: string; name?: string; glyph?: string; kind?: 'primary' | 'danger' | 'soft'; disabled?: boolean; wide?: boolean; grow?: boolean; onPress(): void }) {
  const t = useTheme();
  const accent = !!t.tokens.preset.app?.controls?.accent_primary;
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={name ?? label} accessibilityState={{ disabled: !!disabled }} disabled={disabled} onPress={onPress} hitSlop={4} style={wide ? { alignSelf: 'stretch' } : grow ? { flex: 1 } : undefined}>
      {({ pressed }) => {
        // Not yet: the fill fades, what it says stays.
        const fill = kind === 'danger' ? (pressed ? 'rgb(236,56,72)' : 'rgb(214,40,57)') : kind === 'soft' ? t.glass(pressed ? 0.16 : 0.1) : kind !== 'primary' ? (pressed ? t.glass(0.1) : 'transparent') : disabled ? t.glass(0.3) : accent ? t.color.accent : t.light ? t.color.text : 'rgb(241,241,241)';
        const fg = kind === 'danger' ? '#ffffff' : kind !== 'primary' ? t.color.text : accent ? onFill(t.color.accent) : t.light ? t.color.bg : 'rgb(15,15,15)';
        return (
          <View
            style={{
              height: 36,
              borderRadius: 18,
              paddingHorizontal: 16,
              flexDirection: 'row',
              alignItems: 'center',
              justifyContent: 'center',
              backgroundColor: fill,
              borderWidth: kind ? 0 : 1,
              borderColor: t.glass(0.2),
              opacity: kind && pressed ? 0.85 : 1,
            }}
          >
            {glyph ? <MIcon glyph={glyph} size={18} color={fg} style={{ marginRight: 8 }} /> : null}
            <Text numberOfLines={1} style={[t.font('regular', 14), { color: fg }]}>
              {label}
            </Text>
          </View>
        );
      }}
    </Pressable>
  );
}

/** A dialog's answers, at its right. */
function Answers({ children, wrap }: { children: ReactNode; wrap?: boolean }) {
  return <View style={{ flexDirection: 'row', flexWrap: wrap ? 'wrap' : 'nowrap', justifyContent: 'flex-end', marginTop: 24, columnGap: 8, rowGap: 8 }}>{children}</View>;
}

/** One of your playlists, to mark. */
const PickLine = memo(function PickLine({ r }: { r: PickRow }) {
  return <Row thumbs={r.thumbs} label={r.title} sub={r.sub} tick={r.tick} onPress={() => act({ type: 'PickPlaylist', id: r.id })} />;
});
const pickKey = (r: PickRow) => r.id;
const pickLine = ({ item }: { item: PickRow }) => <PickLine r={item} />;
/** New playlist comes first, as tall as the rest. */
const pickLayout = (_: unknown, i: number) => ({ length: PICK_ROW, offset: PICK_ROW * (i + 1), index: i });

/** Add to playlist: New playlist, then yours, each with its mark; the glass finds one by
 * name; Done across the foot. */
function PickPlaylist({ rows, empty, query, setQuery }: { rows: PickRow[]; empty: boolean; query: string; setQuery(q: string): void }) {
  const t = useTheme();
  const [finding, setFinding] = useState(false);
  // Done sends what was marked and unmarked (`dialogs::Ticks`); closed any other way, nothing.
  const done = useRef(false);
  const find = (on: boolean) => {
    setFinding(on);
    if (!on) setQuery('');
  };
  return (
    <BottomSheet
      title={tr('ui-add-playlist')}
      onClose={() => (done.current ? act({ type: 'PickPlaylistDone' }) : close())}
      right={
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={tr(finding ? 'settings-clear' : 'dialog-search-playlists')}
          onPress={() => find(!finding)}
          style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
        >
          <MIcon glyph={finding ? M.CLOSE : M.SEARCH} size={24} color={t.color.text} />
        </Pressable>
      }
    >
      {(leave) => (
        <>
          {finding ? (
            <View style={{ height: 40, borderRadius: 20, backgroundColor: t.glass(0.1), marginHorizontal: 16, marginBottom: 8, paddingHorizontal: 16, justifyContent: 'center' }}>
              <TextInput
                autoFocus
                value={query}
                onChangeText={setQuery}
                autoCapitalize="none"
                placeholder={tr('dialog-search-playlists')}
                placeholderTextColor={t.color.textDim}
                selectionColor={t.color.accent}
                style={[t.font('regular', 16), { color: t.color.text, paddingVertical: 0 }]}
              />
            </View>
          ) : null}
          <FlatList
            data={rows}
            keyExtractor={pickKey}
            renderItem={pickLine}
            getItemLayout={pickLayout}
            initialNumToRender={12}
            windowSize={7}
            style={{ flexShrink: 1 }}
            keyboardShouldPersistTaps="handled"
            ListHeaderComponent={<Row label={tr('ui-new-playlist')} onPress={() => act({ type: 'NewPlaylist' })} />}
            ListFooterComponent={empty ? <Text style={[t.font('regular', 14), { color: t.color.textDim, marginHorizontal: 16, marginVertical: 12 }]}>{tr('nav-no-results')}</Text> : undefined}
          />
          <View style={{ padding: 12 }}>
            <Btn
              label={tr('ui-done')}
              kind="primary"
              wide
              onPress={() => {
                done.current = true;
                leave();
              }}
            />
          </View>
        </>
      )}
    </BottomSheet>
  );
}

const PICK_ROW = 68;

/** A row of the sheet, 68 tall: a cover (a plus for New playlist), its name over what it
 * holds, and its mark: filled where the song is in it. */
function Row({ thumbs, label, sub, tick, onPress }: { thumbs?: Thumb[]; label: string; sub?: string; tick?: PickRow['tick']; onPress(): void }) {
  const t = useTheme();
  const on = tick === 'on' || tick === 'stays';
  return (
    <Pressable
      accessibilityRole={tick ? 'checkbox' : 'button'}
      accessibilityState={tick ? { checked: on } : undefined}
      accessibilityLabel={label}
      onPress={onPress}
      style={({ pressed }) => ({ height: PICK_ROW, flexDirection: 'row', alignItems: 'center', paddingLeft: 16, backgroundColor: pressed ? t.glass(0.08) : 'transparent' })}
    >
      {thumbs ? (
        <Cover thumbs={thumbs} side={48} radius={2} />
      ) : (
        <View style={{ width: 48, height: 48, borderRadius: 2, backgroundColor: t.glass(0.05), alignItems: 'center', justifyContent: 'center' }}>
          <MIcon glyph={M.ADD} size={24} color={t.color.text} />
        </View>
      )}
      <View style={{ flex: 1, marginLeft: 24 }}>
        <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text, lineHeight: 22 }]}>
          {label}
        </Text>
        {sub ? (
          <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, lineHeight: 16, marginTop: 6 }]}>
            {sub}
          </Text>
        ) : null}
      </View>
      {/* Faint while YouTube Music is asked which have the song. */}
      <View style={{ width: 56, alignItems: 'center', opacity: tick === 'unknown' ? 0.4 : 1 }}>{tick ? <MIcon glyph={M.BOOKMARK} size={24} color={t.color.text} filled={on} /> : null}</View>
    </Pressable>
  );
}

/** A question (`dialogs::confirm`): what it does, Cancel, and its answer in red; a
 * download's (`dialogs.rs`, the large download) is the plain primary. `middle` is another
 * answer between Cancel and it; three that don't fit a row wrap, right-aligned. */
function Confirm({ body, ok, name, act: then, danger, middle }: { body: string; ok: string; name: string; act: object; danger: boolean; middle?: { label: string; act: object } }) {
  const t = useTheme();
  return (
    <>
      <Text style={[t.font('regular', 16), { color: t.color.text, lineHeight: 20 }]}>{body}</Text>
      {middle ? (
        <Answers wrap>
          <Btn label={tr('ui-cancel')} kind="soft" onPress={close} />
          <Btn label={middle.label} kind="soft" onPress={() => act(middle.act)} />
          <Btn label={ok} name={danger ? name : undefined} kind={danger ? 'danger' : 'primary'} onPress={() => act(then)} />
        </Answers>
      ) : (
        // Yes or no, side by side and as wide as each other, as YouTube Music asks.
        <View style={{ flexDirection: 'row', columnGap: 8, marginTop: 22 }}>
          <Btn label={tr('ui-cancel')} kind="soft" grow onPress={close} />
          <Btn label={ok} name={danger ? name : undefined} kind={danger ? 'danger' : 'primary'} grow onPress={() => act(then)} />
        </View>
      )}
    </>
  );
}

/** Song info (`dialogs::song_info_dialog`): the song, its length, then each credited role
 * with its names, one per line; all of it selectable, since names are hard to type. */
function SongInfo({ title, artists, duration, credits }: { title: string; artists: string; duration: string | null; credits: Credit[] | 'none' | 'loading' | 'failed' }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const label = (text: string) => <Text style={[t.font('regular', 12), { color: t.color.textDim, marginBottom: 4 }]}>{text}</Text>;
  const line = (text: string, dim?: boolean) => (
    <Text selectable style={[t.font('regular', 14), { color: dim ? t.color.textDim : t.color.text }]}>
      {text}
    </Text>
  );
  return (
    <>
      <Text selectable style={[t.font('regular', 16), { color: t.color.text }]}>
        {title}
      </Text>
      <Text selectable style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 2, marginBottom: 18 }]}>
        {artists}
      </Text>
      {duration ? (
        <View style={{ marginBottom: 14 }}>
          {label(tr('ui-duration'))}
          {line(duration)}
        </View>
      ) : null}
      {credits === 'loading' ? (
        line(tr('ui-loading'), true)
      ) : credits === 'failed' ? (
        line(tr('dialog-credits-failed'), true)
      ) : credits === 'none' ? null : credits.length === 0 ? (
        line(tr('dialog-no-credits'), true)
      ) : (
        <ScrollView style={{ maxHeight: Math.min(360, Math.max(120, height - 360)) }}>
          {credits.map((c, i) => (
            <View key={i} style={{ marginTop: i > 0 ? 14 : 0 }}>
              {label(c.role)}
              {c.names.map((n, j) => (
                <View key={j} style={{ marginBottom: 4 }}>
                  {line(n)}
                </View>
              ))}
            </View>
          ))}
        </ScrollView>
      )}
      <Answers>
        <Btn label={tr('ui-done')} kind="primary" onPress={close} />
      </Answers>
    </>
  );
}

function NewPlaylist() {
  const t = useTheme();
  const [title, setTitle] = useState('');
  const ok = title.trim().length > 0;
  const create = () => ok && act({ type: 'CreatePlaylist', title });
  return (
    <>
      <Field label={tr('dialog-name')} value={title} onChange={setTitle} placeholder={tr('dialog-my-playlist')} autoFocus onSubmit={create} />
      <Text style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 8, marginLeft: 14 }]}>{tr('dialog-private-desc')}</Text>
      <Answers>
        <Btn label={tr('ui-cancel')} onPress={close} />
        <Btn label={tr('ui-create')} kind="primary" disabled={!ok} onPress={create} />
      </Answers>
    </>
  );
}

/** A text field of the dialogs (`text_field`): outlined, its label inside over what's
 * typed; the outline thickens and whitens while typing in it. */
export function Field({ label, value, onChange, placeholder, multiline, autoFocus, onSubmit }: { label: string; value: string; onChange(v: string): void; placeholder: string; multiline?: boolean; autoFocus?: boolean; onSubmit?(): void }) {
  const t = useTheme();
  const [focus, setFocus] = useState(false);
  const edge = focus ? 2 : 1;
  return (
    <View style={{ minHeight: 56, borderRadius: 8, borderWidth: edge, borderColor: focus ? t.color.text : t.glass(0.2), paddingHorizontal: 14 - edge, paddingTop: 9 - edge, paddingBottom: 8 - edge }}>
      <Text numberOfLines={1} style={[t.font('regular', 12), { color: focus ? t.color.text : t.color.textDim, lineHeight: 16 }]}>
        {label}
      </Text>
      <TextInput
        accessibilityLabel={label}
        autoFocus={autoFocus}
        value={value}
        onChangeText={onChange}
        onFocus={() => setFocus(true)}
        onBlur={() => setFocus(false)}
        onSubmitEditing={onSubmit}
        returnKeyType={multiline ? undefined : 'done'}
        multiline={multiline}
        placeholder={placeholder}
        placeholderTextColor={t.color.textFaint}
        selectionColor={t.color.accent}
        style={[t.font('regular', 16), { minHeight: 22, maxHeight: multiline ? 110 : 22, padding: 0, textAlignVertical: multiline ? 'top' : 'center', color: t.color.text }]}
      />
    </View>
  );
}

const PRIVACY = [
  ['PRIVATE', 'dialog-private'],
  ['UNLISTED', 'dialog-unlisted'],
  ['PUBLIC', 'dialog-public'],
] as const;

/** Edit playlist (`dialogs.rs`, `Dialog::EditPlaylist`): the picture, with Change picture
 * (the system's picker) and Remove picture; the name; the description; and the
 * visibility, none picked until one is (it stays as it is then). What's typed stays here
 * until Save. */
function EditPlaylist({ title: was, description: wasDesc, thumbs, picked, removed }: { title: string; description: string; thumbs: Thumb[]; picked: string | null; removed: boolean }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const [title, setTitle] = useState(was);
  const [description, setDescription] = useState(wasDesc);
  const [privacy, setPrivacy] = useState<string | null>(null);
  const ok = title.trim().length > 0;
  const pick = async () => {
    const r = await getDocumentAsync({ type: 'image/*', copyToCacheDirectory: true });
    if (!r.canceled && r.assets[0]) act({ type: 'CoverPicked', uri: r.assets[0].uri });
  };
  return (
    <>
      <ScrollView style={{ maxHeight: Math.max(220, height - 330) }} keyboardShouldPersistTaps="handled">
        <View accessibilityLabel={tr('dialog-picture')} style={{ flexDirection: 'row', alignItems: 'center' }}>
          {picked ? <Image source={{ uri: picked }} style={{ width: 88, height: 88, borderRadius: 4 }} /> : <Cover thumbs={removed ? [] : thumbs} side={88} radius={4} />}
          <View style={{ flex: 1, marginLeft: 16, alignItems: 'flex-start', gap: 8 }}>
            <Btn label={tr('dialog-change-picture')} glyph={M.IMAGE} onPress={() => void pick()} />
            {removed ? null : <Btn label={tr('dialog-remove-picture')} onPress={() => act({ type: 'RemoveCover' })} />}
          </View>
        </View>
        <View style={{ height: 20 }} />
        <Field label={tr('dialog-name')} value={title} onChange={setTitle} placeholder={tr('dialog-playlist-name')} />
        <View style={{ height: 16 }} />
        <Field label={tr('dialog-description')} value={description} onChange={setDescription} placeholder={tr('dialog-optional-description')} multiline />
        <View style={{ height: 16 }} />
        <Text style={[t.font('regular', 12), { color: t.color.textDim, marginLeft: 14, marginBottom: 8 }]}>{tr('dialog-visibility')}</Text>
        {/* `privacy_picker`: three outlined pills, the one picked filled. */}
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
          {PRIVACY.map(([value, label]) => {
            const on = privacy === value;
            return (
              <Pressable key={value} accessibilityRole="radio" accessibilityState={{ checked: on }} accessibilityLabel={tr(label)} onPress={() => setPrivacy(value)}>
                {({ pressed }) => (
                  <View style={{ height: 32, borderRadius: 8, paddingHorizontal: 12, justifyContent: 'center', backgroundColor: on ? t.color.text : t.glass(pressed ? 0.2 : 0.1) }}>
                    <Text style={[t.font('regular', 14), { color: on ? t.color.onText : t.color.text }]}>{tr(label)}</Text>
                  </View>
                )}
              </Pressable>
            );
          })}
        </View>
      </ScrollView>
      <Answers>
        <Btn label={tr('ui-cancel')} onPress={close} />
        <Btn label={tr('settings-save')} kind="primary" disabled={!ok} onPress={() => act({ type: 'SaveEdit', title, description, privacy })} />
      </Answers>
    </>
  );
}

/** Collaborate (`collaborate_dialog`): Collaborate and Allow new collaborators, each
 * applying at once (so only Done); the invite link to copy; who has joined. Turning it off
 * is asked first, as it removes them. */
function Collaborate({ d }: { d: CollabView }) {
  const t = useTheme();
  const dim = (text: string, size = 13, faint = false) => <Text style={[t.font('regular', size), { color: faint ? t.color.textFaint : t.color.textDim }]}>{text}</Text>;
  const done = (
    <Answers>
      <Btn label={tr('ui-done')} kind="primary" onPress={close} />
    </Answers>
  );
  if (d.loading)
    return (
      <>
        {dim(tr('ui-loading'), 14)}
        {done}
      </>
    );
  if (d.confirmOff)
    return (
      <>
        <Text style={[t.font('regular', 16), { color: t.color.text, marginBottom: 6 }]}>{tr('dialog-stop-collaboration')}</Text>
        {dim(tr('dialog-stop-collaboration-desc'))}
        <Answers>
          <Btn label={tr('ui-cancel')} onPress={() => act({ type: 'CollabTurnOff', on: false })} />
          <Btn label={tr('dialog-turn-off')} kind="primary" disabled={d.busy} onPress={() => act({ type: 'CollabTurnOff', on: true })} />
        </Answers>
      </>
    );
  const row = (label: string, desc: string, on: boolean, type: string) => (
    <View style={{ flexDirection: 'row', alignItems: 'center', paddingVertical: 8 }}>
      <View style={{ flex: 1, marginRight: 14 }}>
        <Text style={[t.font('regular', 16), { color: t.color.text }]}>{label}</Text>
        {dim(desc, 12.5)}
      </View>
      <Toggle on={on} enabled={!d.busy} label={label} onChange={(v) => act({ type, on: v })} />
    </View>
  );
  return (
    <>
      {row(tr('ui-collaborate'), d.allowDesc, d.on, 'CollabSet')}
      {d.on ? row(tr('dialog-new-collaborators'), tr('dialog-new-collaborators-desc'), d.allowNew, 'CollabAllowNew') : null}
      {d.on ? (
        <View style={{ marginTop: 10 }}>
          {d.invite ? (
            <>
              <View style={{ flexDirection: 'row' }}>
                <Btn label={tr('dialog-copy-invite')} glyph={M.LINK} kind="primary" onPress={() => act({ type: 'CopyInvite' })} />
              </View>
              <View style={{ height: 8 }} />
              {dim(tr('dialog-invite-instructions'), 12.5, true)}
            </>
          ) : (
            dim(tr('dialog-invites-off'), 12.5, true)
          )}
          <View style={{ height: 16 }} />
          <Text style={[t.font('regular', 12), { color: t.color.textDim, marginBottom: 8 }]}>{tr('dialog-collaborators')}</Text>
          {d.collaborators.length === 0 ? dim(tr('dialog-no-collaborators'), 13.5) : null}
          {d.collaborators.map((name, i) => (
            <Text key={i} selectable style={[t.font('regular', 14), { color: t.color.text, marginBottom: 4 }]}>
              {name}
            </Text>
          ))}
        </View>
      ) : null}
      {done}
    </>
  );
}
