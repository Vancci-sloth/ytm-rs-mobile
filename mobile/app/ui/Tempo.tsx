// Speed and effects from the player (`shell::tempo_button`'s card), from Now playing's menu
// while Settings › Playback has it on: the speed, the transpose and the reverb, each a
// slider, the reverb's room, and Back to normal. They're Settings › Playback's own rows
// (mobile/rust/src/settings.rs), read and set as there; in a jam they're held normal and
// say why.
import { useEffect, useSyncExternalStore } from 'react';
import { BackHandler, Text, View } from 'react-native';
import { setSetting, tr, useSettings, type SettingRow } from '../core';
import { useTheme } from '../theme';
import { Chip, Pill } from './controls';
import { StepSlider } from './settingControls';
import { BottomSheet } from './Sheet';

const SLIDERS = ['speed', 'transpose', 'reverb'];
/** Where each slider is normal (`ui-back-normal`). */
const NORMAL: Record<string, number> = { speed: 1, transpose: 0, reverb: 0 };

let open = 0;
const subs = new Set<() => void>();
const set = (at: number) => {
  open = at;
  subs.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

/** Bring up Speed and effects (Now playing's menu's row). */
export const openTempo = () => set(Date.now());

/** Where Speed and effects comes up, over everything; Back closes it. */
export function TempoLayer() {
  const at = useSyncExternalStore(subscribe, () => open);
  useEffect(() => {
    if (!at) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      set(0);
      return true;
    });
    return () => sub.remove();
  }, [at]);
  return at ? <TempoSheet key={at} onClose={() => set(0)} /> : null;
}

function TempoSheet({ onClose }: { onClose(): void }) {
  const t = useTheme();
  const view = useSettings('Playback', '');
  const section = view.kind === 'page' ? view.sections.find((s) => s.rows.some((r) => r.key === 'speed')) : undefined;
  const row = (key: string) => section?.rows.find((r) => r.key === key);
  const sliders = SLIDERS.map(row).filter((r): r is SettingRow => r?.control.kind === 'slider');
  const room = row('reverb_room');
  const enabled = sliders.some((r) => r.enabled);
  const normal = sliders.every((r) => r.control.kind !== 'slider' || Math.abs(r.control.value - NORMAL[r.key]) < 0.001);
  const label = [t.font('regular', 16), { color: t.color.text, lineHeight: 22 }];
  return (
    <BottomSheet title={tr('settings-playback-speed')} floating onClose={onClose}>
      {() => (
        <View style={{ paddingHorizontal: 16, paddingBottom: 8 }}>
          {section?.note ? <Text style={[t.font('regular', 14), { color: t.color.textDim, lineHeight: 19, marginBottom: 8 }]}>{section.note}</Text> : null}
          {sliders.map((r) =>
            r.control.kind === 'slider' ? (
              <View key={r.key} style={{ paddingVertical: 8, opacity: r.enabled ? 1 : 0.45 }}>
                <Text style={label}>{r.title}</Text>
                <View style={{ marginTop: 6 }}>
                  <StepSlider spec={r.control} name={r.title} enabled={r.enabled} onChange={(v) => setSetting(r.key, v)} />
                </View>
              </View>
            ) : null,
          )}
          {room?.control.kind === 'choice' ? (
            <View pointerEvents={room.enabled ? 'auto' : 'none'} style={{ paddingVertical: 8, opacity: room.enabled ? 1 : 0.45 }}>
              <Text style={label}>{room.title}</Text>
              <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginTop: 10 }}>
                {room.control.options.map((o) => (
                  <Chip key={o.value} label={o.label} selected={room.control.kind === 'choice' && o.value === room.control.value} onPress={() => setSetting('reverb_room', o.value)} />
                ))}
              </View>
            </View>
          ) : null}
          <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 12 }}>
            <Pill
              label={tr('ui-back-normal')}
              disabled={normal || !enabled}
              onPress={() => {
                for (const key of SLIDERS) setSetting(key, NORMAL[key]);
              }}
            />
          </View>
        </View>
      )}
    </BottomSheet>
  );
}
