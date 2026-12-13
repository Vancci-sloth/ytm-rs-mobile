// Listen together (`jam::page`): start a jam or join one with its code; in one, its code
// and link to share, what guests may do, leaving (or ending it), and who's listening.
// The room and its playback are the core's (`crate::player::jam`, mobile/rust/src/play.rs).
import { useState } from 'react';
import { ActivityIndicator, ScrollView, Text, TextInput, View } from 'react-native';
import { player, tr, useAccount, usePlayer, type Jam as Room } from '../core';
import YtmCore from '../modules/ytm-core';
import { useTheme } from '../theme';
import { Pill } from '../ui/controls';
import { I, Icon } from '../ui/icon';
import { Dropdown, Toggle } from '../ui/settingControls';
import { GUTTER } from '../ui/Shelf';
import { Divider, SettingRow, SettingsSection } from './Settings';

/** `theme::RED`. */
const RED = 'rgb(255,48,72)';

export function Jam() {
  const jam = usePlayer()?.jam;
  return (
    <ScrollView contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }} keyboardShouldPersistTaps="handled">
      {!jam ? null : jam.active ? <InRoom jam={jam} /> : <Lobby jam={jam} />}
    </ScrollView>
  );
}

function Dim({ text, style }: { text: string; style?: object }) {
  const t = useTheme();
  return <Text style={[t.font('regular', 13.5), { color: t.color.textDim }, style]}>{text}</Text>;
}

/** A text box on the glass (`lobby`'s). */
function Field({ value, hint, onChange, onSubmit, big, width }: { value: string; hint: string; onChange(v: string): void; onSubmit?(): void; big?: boolean; width?: number }) {
  const t = useTheme();
  return (
    <TextInput
      defaultValue={value}
      onChangeText={onChange}
      onSubmitEditing={onSubmit}
      placeholder={hint}
      placeholderTextColor={t.color.textFaint}
      selectionColor={t.color.accent}
      autoCorrect={false}
      autoCapitalize={big ? 'characters' : 'words'}
      maxLength={big ? 12 : 32}
      returnKeyType={big ? 'go' : 'done'}
      style={[
        big ? t.font('semibold', 16) : t.font('regular', 14),
        {
          width,
          flex: width ? undefined : 1,
          height: big ? 42 : 36,
          borderRadius: t.corner(10),
          paddingHorizontal: big ? 14 : 12,
          paddingVertical: 0,
          color: t.color.text,
          backgroundColor: t.glass(0.08),
        },
      ]}
    />
  );
}

/** Not in a jam: the name others see, Start, and joining with a code. */
function Lobby({ jam }: { jam: Room }) {
  const t = useTheme();
  const account = useAccount();
  const [name, setName] = useState(jam.name);
  const [code, setCode] = useState(jam.codeInput);
  const hint = account?.name || tr('jam-guest');
  const me = name.trim() || account?.name?.trim() || tr('jam-guest');
  const join = () => player({ type: 'JamJoin', code, name: me });
  return (
    <View>
      {/* In a flat list the words start where its rows do. */}
      <Dim text={tr('jam-intro')} style={{ marginTop: 6, marginHorizontal: t.tokens.preset.app?.settings_flat ? 8 : 0 }} />
      <SettingsSection title={tr('jam-start')}>
        <SettingRow title={tr('jam-name')} desc={tr('jam-name-desc')}>
          <Field
            value={jam.name}
            hint={hint}
            width={200}
            onChange={(v) => {
              setName(v);
              player({ type: 'JamName', name: v });
            }}
          />
        </SettingRow>
        <Divider />
        <SettingRow title={tr('jam-host-session')} desc={tr('jam-host-desc')}>
          <Pill label={tr('jam-start-button')} glyph={I.USERS} primary onPress={() => player({ type: 'JamStart', name: me })} />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={tr('jam-join-session')}>
        <View style={{ paddingTop: 12, paddingBottom: 14 }}>
          <Dim text={tr('jam-join-desc')} />
          <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 10, columnGap: 10 }}>
            <Field
              value={jam.codeInput}
              hint="ABC234"
              big
              onChange={(v) => {
                setCode(v);
                player({ type: 'JamCode', code: v });
              }}
              onSubmit={join}
            />
            <Pill label={tr('jam-join-button')} primary onPress={join} />
          </View>
          {jam.error ? <Text style={[t.font('regular', 13), { color: RED, marginTop: 8 }]}>{jam.error}</Text> : null}
        </View>
      </SettingsSection>
    </View>
  );
}

/** In a jam (`room`): its code to share, what guests may do, leaving, and who's in it. */
/** Host: how many songs each guest may have waiting (`guest_waiting_row`): 5, 10, 20 or
 * no limit, a choice of radios. A guest over it is told so (`jam-queue-limit`). */
function GuestWaiting({ songs }: { songs: number | null }) {
  const opened = useState(false);
  const options = [5, 10, 20].map((n) => ({ value: String(n), label: String(n) })).concat([{ value: 'unlimited', label: tr('jam-guest-waiting-unlimited') }]);
  const value = songs == null ? 'unlimited' : String(songs);
  const label = options.find((o) => o.value === value)?.label ?? value;
  return (
    <SettingRow title={tr('jam-guest-waiting')} desc={tr('jam-guest-waiting-desc')} onPress={() => opened[1](true)}>
      <Dropdown value={value} label={label} options={options} width={150} name={tr('jam-guest-waiting')} opened={opened} onPick={(v) => player({ type: 'JamGuestWaiting', songs: v === 'unlimited' ? null : Number(v) })} />
    </SettingRow>
  );
}

function InRoom({ jam }: { jam: Room }) {
  const t = useTheme();
  const code = jam.code ?? '';
  const copy = (link: boolean) => {
    YtmCore.copy(link ? (jam.link ?? '') : code);
    player({ type: 'JamCopied', link });
  };
  const guestCan = jam.queue ? (jam.control ? 'jam-guest-can-do-both' : 'jam-guest-can-add') : jam.control ? 'jam-guest-can-control' : 'jam-host-controls';
  return (
    <View>
      <SettingsSection title="" heading={false} first>
        <View style={{ paddingTop: 16, paddingBottom: 16 }}>
          <Dim text={tr(jam.host ? 'jam-share-code' : 'jam-you-joined')} />
          <Text style={[t.font('bold', 40), { color: t.color.text, marginTop: 6 }]}>{code.split('').join(' ')}</Text>
          {jam.status ? (
            <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 8 }}>
              <ActivityIndicator size={14} color={t.color.textDim} />
              <Dim text={jam.status} />
            </View>
          ) : null}
          <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginTop: 10 }}>
            <Pill label={tr('ui-copy-link')} glyph={I.LINK} primary onPress={() => copy(true)} />
            <Pill label={tr('jam-copy-code')} glyph={I.COPY} onPress={() => copy(false)} />
          </View>
        </View>
      </SettingsSection>
      <SettingsSection title={tr('settings-playback')}>
        {jam.host ? (
          <>
            <SettingRow title={tr('jam-allow-add')} desc={tr('jam-allow-add-desc')}>
              <Toggle on={jam.queue} label={tr('jam-allow-add')} onChange={(on) => player({ type: 'JamControl', queue: on })} />
            </SettingRow>
            <Divider />
            {jam.queue ? (
              <>
                <GuestWaiting songs={jam.guestWaiting} />
                <Divider />
              </>
            ) : null}
            <SettingRow title={tr('jam-allow-control')} desc={tr('jam-allow-control-desc')}>
              <Toggle on={jam.control} label={tr('jam-allow-control')} onChange={(on) => player({ type: 'JamControl', control: on })} />
            </SettingRow>
          </>
        ) : (
          <SettingRow title={tr('jam-follow-host')} desc={tr(guestCan)} />
        )}
        <Divider />
        <SettingRow title={tr(jam.host ? 'jam-end' : 'jam-leave')} desc={tr(jam.host ? 'jam-end-desc' : 'jam-leave-desc')}>
          <Pill label={tr(jam.host ? 'jam-end-button' : 'jam-leave-button')} glyph={I.LOG_OUT} onPress={() => player({ type: 'JamLeave' })} />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={tr('jam-people')} value={jam.people}>
        <View style={{ paddingVertical: 6 }}>
          {jam.members.map((m, i) => (
            <View key={i} style={{ height: 40, flexDirection: 'row', alignItems: 'center' }}>
              <View style={{ width: 34, paddingLeft: 3 }}>
                <Icon glyph={m.host ? I.CROWN : I.HEADPHONES} size={17} color={m.host ? t.color.accent : t.color.textDim} />
              </View>
              <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text, flex: 1 }]}>
                {m.name}
              </Text>
              {m.host ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginRight: 4 }]}>{tr('jam-host')}</Text> : null}
            </View>
          ))}
        </View>
      </SettingsSection>
    </View>
  );
}
