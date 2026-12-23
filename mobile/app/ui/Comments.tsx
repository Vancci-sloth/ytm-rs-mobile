// Now playing's Comments panel (`ui::comments::panel`), as the core keeps it
// (mobile/rust/src/comments_view.rs): the count with Top and Newest, the box to comment
// in, then the comments, their replies opening under them, and "Show more".
import { memo, useState } from 'react';
import { FlatList, Image, Pressable, Text, TextInput, View } from 'react-native';
import { act, commentsAct, useAccount, useComments, type CommentRow } from '../core';
import { useTheme } from '../theme';
import { Pill } from './controls';
import { I, Icon } from './icon';

const INDENT = 44;

/** A tap-able bit of text, semibold, with a glyph before it (`link`). */
function Link({ label, glyph, onPress }: { label: string; glyph?: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable onPress={onPress} hitSlop={6} style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', alignSelf: 'flex-start', paddingHorizontal: 6, paddingVertical: 4, marginLeft: -6, borderRadius: 14, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
      {glyph ? <Icon glyph={glyph} size={14} color={t.color.text} style={{ width: 14, marginRight: 6 }} /> : null}
      <Text style={[t.font('semibold', 12.5), { color: t.color.text }]}>{label}</Text>
    </Pressable>
  );
}

/** A rounded field (`field`): a comment or a reply being written. */
function Field({ value, hint, onChange }: { value: string; hint: string; onChange(v: string): void }) {
  const t = useTheme();
  const [focus, setFocus] = useState(false);
  return (
    <TextInput
      value={value}
      onChangeText={onChange}
      onFocus={() => setFocus(true)}
      onBlur={() => setFocus(false)}
      placeholder={hint}
      placeholderTextColor={t.color.textFaint}
      selectionColor={t.color.accent}
      style={[t.font('regular', 14), { height: 40, borderRadius: 20, paddingHorizontal: 16, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(focus ? 0.14 : 0.1), borderWidth: 1, borderColor: t.glass(focus ? 0.4 : 0.1) }]}
    />
  );
}

const Comment = memo(function Comment({ c, texts, signedIn, replyDraft, sending }: { c: Extract<CommentRow, { kind: 'comment' }>; texts: Record<string, string>; signedIn: boolean; replyDraft: string; sending: boolean }) {
  const t = useTheme();
  const size = c.depth === 0 ? 32 : 24;
  const [draft, setDraft] = useState(replyDraft);
  return (
    <View style={{ marginLeft: INDENT * Math.min(c.depth, 2), paddingVertical: 10, paddingHorizontal: 8, flexDirection: 'row' }}>
      <View style={{ width: size, height: size, borderRadius: size / 2, overflow: 'hidden', backgroundColor: t.glass(0.12) }}>{c.avatar ? <Image source={{ uri: c.avatar }} style={{ width: size, height: size }} /> : null}</View>
      <View style={{ flex: 1, marginLeft: 12 }}>
        {/* @handle · time; the uploader's own handle on a pill, as YouTube marks it. */}
        <View style={{ flexDirection: 'row', alignItems: 'center' }}>
          {c.creator ? (
            <View style={{ backgroundColor: t.color.textDim, borderRadius: 10, paddingHorizontal: 6, height: 20, justifyContent: 'center', flexShrink: 1 }}>
              <Text numberOfLines={1} style={[t.font('semibold', 13), { color: '#000000' }]}>
                {c.author}
              </Text>
            </View>
          ) : (
            <Text numberOfLines={1} style={[t.font('semibold', 13), { color: t.color.text, flexShrink: 1 }]}>
              {c.author}
            </Text>
          )}
          <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, marginLeft: 6 }]}>
            {c.published}
          </Text>
        </View>
        <Text numberOfLines={6} style={[t.font('regular', 14), { color: t.color.text, marginTop: 4, lineHeight: 20 }]}>
          {c.lead ? <Text style={t.font('semibold', 14)}>{c.lead}</Text> : null}
          {c.text}
        </Text>
        <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 8, columnGap: 16 }}>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={c.liked ? texts.unlike : texts.like}
            onPress={() => commentsAct({ type: 'Like', id: c.id, action: c.likeAction, on: !c.liked })}
            hitSlop={6}
            style={{ flexDirection: 'row', alignItems: 'center' }}
          >
            <Icon glyph={I.THUMBS_UP} size={15} color={c.liked ? t.color.text : t.color.textDim} />
            <Text style={[t.font(c.liked ? 'semibold' : 'regular', 12.5), { color: c.liked ? t.color.text : t.color.textDim, marginLeft: 7 }]}>{c.likes}</Text>
          </Pressable>
          {c.hearted ? <Icon glyph={I.HEART} size={14} color={t.color.accent} /> : null}
          <Link label={texts.reply} onPress={() => commentsAct({ type: 'Reply', id: c.id, prefill: c.prefill })} />
        </View>
        {c.toggle ? (
          <View style={{ marginTop: 6 }}>
            <Link label={c.toggle.label} glyph={c.toggle.open ? I.CHEVRON_UP : I.CHEVRON_DOWN} onPress={() => commentsAct({ type: 'Toggle', id: c.id, token: c.toggle!.token })} />
          </View>
        ) : null}
        {c.replying ? (
          signedIn ? (
            <View style={{ marginTop: 8 }}>
              <Field
                value={draft}
                hint={texts.newReply}
                onChange={(v) => {
                  setDraft(v);
                  commentsAct({ type: 'ReplyDraft', text: v });
                }}
              />
              <View style={{ flexDirection: 'row', justifyContent: 'flex-end', columnGap: 8, marginTop: 8 }}>
                <Pill label={texts.cancel} onPress={() => commentsAct({ type: 'CancelReply' })} />
                <Pill label={texts.reply} primary disabled={!draft.trim() || sending} onPress={() => commentsAct({ type: 'SendReply', params: c.replyParams, thread: c.thread })} />
              </View>
            </View>
          ) : (
            <View style={{ marginTop: 8, flexDirection: 'row', alignItems: 'center', columnGap: 8 }}>
              <Text style={[t.font('regular', 14), { color: t.color.text, flex: 1 }]}>{texts.signInReply}</Text>
              <Pill label={texts.cancel} onPress={() => commentsAct({ type: 'CancelReply' })} />
              <Pill label={texts.signInButton} primary onPress={() => commentsAct({ type: 'SignIn' })} />
            </View>
          )
        ) : null}
      </View>
    </View>
  );
});

/** The box at the top (`composer`): signed in, a field to comment in; signed out, a
 * prompt to sign in. */
function Composer({ texts, signedIn, canCompose, draft: kept, sending, note }: { texts: Record<string, string>; signedIn: boolean; canCompose: boolean; draft: string; sending: boolean; note: string | null }) {
  const t = useTheme();
  const account = useAccount();
  const [draft, setDraft] = useState(kept);
  const [focus, setFocus] = useState(false);
  return (
    <View style={{ flexDirection: 'row', paddingHorizontal: 8, paddingBottom: 14 }}>
      <View style={{ width: 32, height: 32, borderRadius: 16, overflow: 'hidden', backgroundColor: t.glass(0.14), marginTop: 4 }}>
        {signedIn && account.avatar ? <Image source={{ uri: account.avatar }} style={{ width: 32, height: 32 }} /> : null}
      </View>
      <View style={{ flex: 1, marginLeft: 12 }}>
        {!signedIn ? (
          <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 8, minHeight: 40 }}>
            <Text style={[t.font('regular', 14), { color: t.color.text, flex: 1 }]}>{texts.signIn}</Text>
            <Pill label={texts.signInButton} primary onPress={() => act({ type: 'SignIn' })} />
          </View>
        ) : canCompose ? (
          <View onTouchStart={() => setFocus(true)}>
            <Field
              value={draft}
              hint={texts.new}
              onChange={(v) => {
                setDraft(v);
                commentsAct({ type: 'Draft', text: v });
              }}
            />
            {focus || draft.trim() ? (
              <View style={{ flexDirection: 'row', justifyContent: 'flex-end', columnGap: 8, marginTop: 8 }}>
                <Pill
                  label={texts.cancel}
                  onPress={() => {
                    setDraft('');
                    setFocus(false);
                    commentsAct({ type: 'CancelComment' });
                  }}
                />
                <Pill label={texts.post} primary disabled={!draft.trim() || sending} onPress={() => commentsAct({ type: 'SendComment' })} />
              </View>
            ) : null}
          </View>
        ) : (
          <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 11 }]}>{texts.composeOff}</Text>
        )}
        {note ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 8 }]}>{note}</Text> : null}
      </View>
    </View>
  );
}

export const CommentsPanel = memo(function CommentsPanel({ onScroll }: { onScroll(): void }) {
  const t = useTheme();
  const c = useComments();
  if (!c) return null;
  const tx = c.texts;
  if (c.load !== 'ready') {
    return (
      <View style={{ padding: 8 }}>
        <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{c.load === 'loading' ? tx.loading : c.load === 'off' ? tx.off : tx.failed}</Text>
        {c.load === 'failed' ? (
          <View style={{ marginTop: 8 }}>
            <Link label={tx.tryAgain} onPress={() => commentsAct({ type: 'Retry' })} />
          </View>
        ) : null}
      </View>
    );
  }
  return (
    <View style={{ flex: 1 }}>
      <View style={{ flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8, marginBottom: 10 }}>
        <Text style={[t.font('semibold', 15), { color: t.color.text, flex: 1 }]}>{c.count}</Text>
        {c.sortable
          ? [false, true].map((newest) => {
              const on = c.newest === newest;
              return (
                <Pressable
                  key={String(newest)}
                  onPress={() => commentsAct({ type: 'Sort', newest })}
                  style={({ pressed }) => ({ height: 30, paddingHorizontal: 12, marginLeft: 8, borderRadius: 15, justifyContent: 'center', backgroundColor: on ? t.color.text : t.glass(pressed ? 0.16 : 0.09) })}
                >
                  <Text style={[t.font('semibold', 13), { color: on ? t.color.onText : t.color.text }]}>{newest ? tx.newest : tx.top}</Text>
                </Pressable>
              );
            })
          : null}
      </View>
      <FlatList
        data={c.sorting ? [] : c.rows}
        keyExtractor={(r) => (r.kind === 'comment' ? `c${r.id}` : `m${r.token}`)}
        onScrollBeginDrag={onScroll}
        ListHeaderComponent={<Composer texts={tx} signedIn={c.signedIn} canCompose={c.canCompose} draft={c.draft} sending={c.sending} note={c.note} />}
        ListEmptyComponent={<Text style={[t.font('regular', 13), { color: t.color.textDim, marginLeft: 8 }]}>{c.sorting ? tx.loading : tx.empty}</Text>}
        ListFooterComponent={<View style={{ height: 24 }} />}
        renderItem={({ item: r }) =>
          r.kind === 'comment' ? (
            <Comment c={r} texts={tx} signedIn={c.signedIn} replyDraft={c.replyDraft} sending={c.sending} />
          ) : (
            <View style={{ marginLeft: INDENT * Math.min(r.depth, 2) + 8, paddingVertical: 8 }}>
              {r.state === 'pending' ? (
                <Text style={[t.font('regular', 12.5), { color: t.color.textDim }]}>{r.label}</Text>
              ) : (
                <Link label={r.label} glyph={r.state === 'idle' ? I.CHEVRON_DOWN : undefined} onPress={() => commentsAct({ type: 'Fetch', token: r.token })} />
              )}
            </View>
          )
        }
      />
    </View>
  );
});
