// The dialogs over the pages (`dialogs::show_dialog`), as the core keeps them: Add to
// playlist, its playlists ticked where the song already is; New playlist; and a question
// to confirm (`dialogs::confirm`: Clear cache); Song info, with the song's credits as
// they come; Edit playlist and Collaborate, from your own playlist's More menu. Each tick
// applies at once, so Add to playlist has only Done; Back or a tap outside closes any of
// them.
import { useEffect, useState } from 'react';
import { BackHandler, Image, Pressable, ScrollView, Text, TextInput, View, useWindowDimensions } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import { act, tr, useDialog, type Collaborate as CollabView, type Credit, type PickRow, type Thumb } from '../core';
import { useTheme } from '../theme';
import { Pill } from './controls';
import { Cover } from './Cover';
import { I, Icon } from './icon';
import { Toggle } from './settingControls';

const close = () => act({ type: 'CloseDialog' });
const TITLES = { PickPlaylist: 'ui-add-playlist', SongInfo: 'ui-song-info', NewPlaylist: 'ui-new-playlist', EditPlaylist: 'dialog-edit-playlist', Collaborate: 'ui-collaborate' } as const;

export function DialogLayer() {
  const t = useTheme();
  const [query, setQuery] = useState('');
  const d = useDialog(query);
  const { width } = useWindowDimensions();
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
  return (
    <View style={{ position: 'absolute', inset: 0, justifyContent: 'center', alignItems: 'center' }}>
      <Pressable style={{ position: 'absolute', inset: 0, backgroundColor: t.shade(0.55) }} onPress={close} />
      <View style={{ width: Math.min(440, width - 48), borderRadius: t.tokens.radius.menu, backgroundColor: t.color.menuSolid, paddingLeft: 26, paddingRight: 26, paddingTop: 24, paddingBottom: 22, elevation: 16 }}>
        <Text style={[t.font('bold', 22), { color: t.color.text, marginBottom: d.kind === 'Confirm' ? 10 : 18 }]}>
          {d.kind === 'Confirm' ? d.title : tr(TITLES[d.kind])}
        </Text>
        {d.kind === 'SongInfo' ? (
          <SongInfo title={d.title} artists={d.artists} duration={d.duration} credits={d.credits} />
        ) : d.kind === 'PickPlaylist' ? (
          <PickPlaylist rows={d.rows} empty={d.empty} query={query} setQuery={setQuery} />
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

function PickPlaylist({ rows, empty, query, setQuery }: { rows: PickRow[]; empty: boolean; query: string; setQuery(q: string): void }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  // As tall as the list, up to 340, leaving room for the rest of the dialog.
  const tall = Math.min(340, Math.max(120, height - 300));
  return (
    <>
      <Row glyph={I.LIST_PLUS} label={tr('ui-new-playlist')} onPress={() => act({ type: 'NewPlaylist' })} />
      <View style={{ height: 1, backgroundColor: t.glass(0.08), marginVertical: 6 }} />
      <View style={{ height: 38, borderRadius: 19, backgroundColor: t.glass(0.09), flexDirection: 'row', alignItems: 'center', marginBottom: 6 }}>
        <Icon glyph={I.SEARCH} size={15} color={t.color.textDim} style={{ marginLeft: 12, width: 15 }} />
        <TextInput
          value={query}
          onChangeText={setQuery}
          placeholder={tr('dialog-search-playlists')}
          placeholderTextColor={t.color.textFaint}
          selectionColor={t.color.accent}
          style={[t.font('regular', 14), { flex: 1, color: t.color.text, marginLeft: 9, paddingVertical: 0 }]}
        />
        {query ? (
          <Pressable accessibilityLabel={tr('settings-clear')} onPress={() => setQuery('')} hitSlop={6} style={({ pressed }) => ({ width: 26, height: 26, borderRadius: 13, marginRight: 6, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
            <Icon glyph={I.X} size={14} color={t.color.textDim} />
          </Pressable>
        ) : null}
      </View>
      <ScrollView style={{ maxHeight: tall }} keyboardShouldPersistTaps="handled">
        {rows.map((r) => (
          <Row key={r.id} thumbs={r} label={r.title} tick={r.tick} onPress={() => act({ type: 'PickPlaylist', id: r.id })} />
        ))}
      </ScrollView>
      {empty ? <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 10 }]}>{tr('nav-no-results')}</Text> : null}
      <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 18 }}>
        <Pill label={tr('ui-done')} primary onPress={close} />
      </View>
    </>
  );
}

/** A row of the dialog, 52 tall: a cover or a glyph, the label, and a tick box. */
function Row({ thumbs, glyph, label, tick, onPress }: { thumbs?: Pick<PickRow, 'thumbs'>; glyph?: string; label: string; tick?: PickRow['tick']; onPress(): void }) {
  const t = useTheme();
  const on = tick === 'on' || tick === 'stays';
  return (
    <Pressable
      accessibilityRole={tick ? 'checkbox' : 'button'}
      accessibilityState={tick ? { checked: on } : undefined}
      accessibilityLabel={label}
      onPress={onPress}
      style={({ pressed }) => ({ height: 52, flexDirection: 'row', alignItems: 'center', borderRadius: 10, backgroundColor: pressed ? t.glass(0.08) : 'transparent' })}
    >
      <View style={{ marginLeft: 8, width: 40, height: 40 }}>
        {thumbs ? (
          <Cover thumbs={thumbs.thumbs} side={40} radius={6} />
        ) : (
          <View style={{ width: 40, height: 40, borderRadius: 6, backgroundColor: t.glassPanel(0.1), alignItems: 'center', justifyContent: 'center' }}>
            <Icon glyph={glyph ?? I.LIST_PLUS} size={18} color={t.color.text} />
          </View>
        )}
      </View>
      <Text numberOfLines={1} style={[t.font('semibold', 14), { flex: 1, color: t.color.text, marginLeft: 14, marginRight: 12 }]}>
        {label}
      </Text>
      {tick ? (
        // Faint while YouTube Music is asked which have the song.
        <View
          style={{
            width: 20,
            height: 20,
            marginRight: 12,
            borderRadius: 6,
            borderWidth: on ? 0 : 1.5,
            borderColor: t.color.textDim,
            opacity: tick === 'unknown' ? 0.4 : 1,
            backgroundColor: on ? t.color.text : 'transparent',
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          {on ? <Icon glyph={I.CHECK} size={14} color={t.color.onText} /> : null}
        </View>
      ) : null}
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
      <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{body}</Text>
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'flex-end', marginTop: 22, columnGap: 10, rowGap: 10 }}>
        <Pill label={tr('ui-cancel')} onPress={close} />
        {middle ? <Pill label={middle.label} onPress={() => act(middle.act)} /> : null}
        {danger ? (
          <Pressable accessibilityRole="button" accessibilityLabel={name} onPress={() => act(then)}>
            {({ pressed }) => (
              <View style={{ height: 38, borderRadius: 19, paddingHorizontal: 20, justifyContent: 'center', backgroundColor: pressed ? 'rgb(236,56,72)' : 'rgb(214,40,57)' }}>
                <Text style={[t.font('semibold', 14), { color: '#ffffff' }]}>{ok}</Text>
              </View>
            )}
          </Pressable>
        ) : (
          <Pill label={ok} primary onPress={() => act(then)} />
        )}
      </View>
    </>
  );
}

/** Song info (`dialogs::song_info_dialog`): the song, its length, then each credited role
 * with its names, one per line; all of it selectable, since names are hard to type. */
function SongInfo({ title, artists, duration, credits }: { title: string; artists: string; duration: string | null; credits: Credit[] | 'none' | 'loading' | 'failed' }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const label = (text: string) => <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginBottom: 8 }]}>{text}</Text>;
  const line = (text: string, dim?: boolean) => (
    <Text selectable style={[t.font('regular', 14), { color: dim ? t.color.textDim : t.color.text }]}>
      {text}
    </Text>
  );
  return (
    <>
      <Text selectable style={[t.font('semibold', 15), { color: t.color.text }]}>
        {title}
      </Text>
      <Text selectable style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2, marginBottom: 18 }]}>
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
      <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 24 }}>
        <Pill label={tr('ui-done')} primary onPress={close} />
      </View>
    </>
  );
}

function NewPlaylist() {
  const t = useTheme();
  const [title, setTitle] = useState('');
  const [focus, setFocus] = useState(false);
  const ok = title.trim().length > 0;
  const create = () => ok && act({ type: 'CreatePlaylist', title });
  return (
    <>
      <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginBottom: 8 }]}>{tr('dialog-name')}</Text>
      <TextInput
        autoFocus
        value={title}
        onChangeText={setTitle}
        onFocus={() => setFocus(true)}
        onBlur={() => setFocus(false)}
        onSubmitEditing={create}
        returnKeyType="done"
        placeholder={tr('dialog-my-playlist')}
        placeholderTextColor={t.color.textFaint}
        selectionColor={t.color.accent}
        style={[
          t.font('regular', 14),
          { height: 42, borderRadius: 10, paddingHorizontal: 14, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(focus ? 0.11 : 0.08), borderWidth: 1, borderColor: t.glass(focus ? 0.24 : 0.06) },
        ]}
      />
      <Text style={[t.font('regular', 12.5), { color: t.color.textFaint, marginTop: 8 }]}>{tr('dialog-private-desc')}</Text>
      <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 24, columnGap: 10 }}>
        <Pill label={tr('ui-cancel')} onPress={close} />
        <Pill label={tr('ui-create')} primary disabled={!ok} onPress={create} />
      </View>
    </>
  );
}

/** A field's label over it (`field_label`). */
function Label({ text }: { text: string }) {
  const t = useTheme();
  return <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginBottom: 8 }]}>{text}</Text>;
}

/** A text field of the dialogs (`text_field`): glass, brighter while typing in it. */
function Field({ value, onChange, placeholder, multiline }: { value: string; onChange(v: string): void; placeholder: string; multiline?: boolean }) {
  const t = useTheme();
  const [focus, setFocus] = useState(false);
  return (
    <TextInput
      value={value}
      onChangeText={onChange}
      onFocus={() => setFocus(true)}
      onBlur={() => setFocus(false)}
      multiline={multiline}
      placeholder={placeholder}
      placeholderTextColor={t.color.textFaint}
      selectionColor={t.color.accent}
      style={[
        t.font('regular', 14),
        {
          minHeight: multiline ? 84 : 42,
          maxHeight: multiline ? 140 : 42,
          borderRadius: 10,
          paddingHorizontal: 14,
          paddingVertical: multiline ? 10 : 0,
          textAlignVertical: multiline ? 'top' : 'center',
          color: t.color.text,
          backgroundColor: t.glass(focus ? 0.11 : 0.08),
          borderWidth: 1,
          borderColor: t.glass(focus ? 0.24 : 0.06),
        },
      ]}
    />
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
        <Label text={tr('dialog-picture')} />
        <View style={{ flexDirection: 'row', alignItems: 'center' }}>
          {picked ? <Image source={{ uri: picked }} style={{ width: 88, height: 88, borderRadius: 8 }} /> : <Cover thumbs={removed ? [] : thumbs} side={88} radius={8} />}
          <View style={{ flex: 1, marginLeft: 18, flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
            <Pill label={tr('dialog-change-picture')} glyph={I.UPLOAD} onPress={() => void pick()} />
            {removed ? null : <Pill label={tr('dialog-remove-picture')} onPress={() => act({ type: 'RemoveCover' })} />}
          </View>
        </View>
        <View style={{ height: 16 }} />
        <Label text={tr('dialog-name')} />
        <Field value={title} onChange={setTitle} placeholder={tr('dialog-playlist-name')} />
        <View style={{ height: 16 }} />
        <Label text={tr('dialog-description')} />
        <Field value={description} onChange={setDescription} placeholder={tr('dialog-optional-description')} multiline />
        <View style={{ height: 16 }} />
        <Label text={tr('dialog-visibility')} />
        {/* `privacy_picker`: three on a glass track, the one picked filled. */}
        <View style={{ height: 38, borderRadius: 10, backgroundColor: t.glass(0.08), flexDirection: 'row', padding: 3 }}>
          {PRIVACY.map(([value, label]) => {
            const on = privacy === value;
            return (
              <Pressable
                key={value}
                accessibilityRole="radio"
                accessibilityState={{ checked: on }}
                accessibilityLabel={tr(label)}
                onPress={() => setPrivacy(value)}
                style={({ pressed }) => ({ flex: 1, borderRadius: 8, alignItems: 'center', justifyContent: 'center', backgroundColor: on ? t.color.text : pressed ? t.glass(0.06) : 'transparent' })}
              >
                <Text style={[t.font('semibold', 13), { color: on ? t.color.onText : t.color.text }]}>{tr(label)}</Text>
              </Pressable>
            );
          })}
        </View>
      </ScrollView>
      <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 24, columnGap: 10 }}>
        <Pill label={tr('ui-cancel')} onPress={close} />
        <Pill label={tr('settings-save')} primary disabled={!ok} onPress={() => act({ type: 'SaveEdit', title, description, privacy })} />
      </View>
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
    <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 24 }}>
      <Pill label={tr('ui-done')} primary onPress={close} />
    </View>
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
        <Text style={[t.font('semibold', 15), { color: t.color.text, marginBottom: 6 }]}>{tr('dialog-stop-collaboration')}</Text>
        {dim(tr('dialog-stop-collaboration-desc'))}
        <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 24, columnGap: 10 }}>
          <Pill label={tr('ui-cancel')} onPress={() => act({ type: 'CollabTurnOff', on: false })} />
          <Pill label={tr('dialog-turn-off')} primary disabled={d.busy} onPress={() => act({ type: 'CollabTurnOff', on: true })} />
        </View>
      </>
    );
  const row = (label: string, desc: string, on: boolean, type: string) => (
    <View style={{ flexDirection: 'row', alignItems: 'center', paddingVertical: 8 }}>
      <View style={{ flex: 1, marginRight: 14 }}>
        <Text style={[t.font('semibold', 14), { color: t.color.text }]}>{label}</Text>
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
                <Pill label={tr('dialog-copy-invite')} glyph={I.LINK} primary onPress={() => act({ type: 'CopyInvite' })} />
              </View>
              <View style={{ height: 8 }} />
              {dim(tr('dialog-invite-instructions'), 12.5, true)}
            </>
          ) : (
            dim(tr('dialog-invites-off'), 12.5, true)
          )}
          <View style={{ height: 16 }} />
          <Label text={tr('dialog-collaborators')} />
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
