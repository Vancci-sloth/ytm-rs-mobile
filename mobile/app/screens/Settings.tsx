// Settings (`pages::settings_sheet`), as a narrow window shows it, which is a phone's
// layout: the search box and the categories under their groups; a category's page of
// sections; or, while searching, what's found in all of them under each category's name
// (docs/mobile/ui-spec.md §4). The core lays every row out (mobile/rust/src/settings.rs);
// this draws them.
import { useState, type ReactNode } from 'react';
import { ActivityIndicator, Pressable, ScrollView, Text, TextInput, View } from 'react-native';
import { openSettings, setSetting, tr, useSettings, useShell, type SettingRow as Row, type SettingSection, type SettingsTabRow } from '../core';
import { useTheme } from '../theme';
import { Pill } from '../ui/controls';
import { I, Icon, glyphOf } from '../ui/icon';
import { Dropdown, PathIcon, StepSlider, Toggle } from '../ui/settingControls';
import { GUTTER } from '../ui/Shelf';

/** A section (`settings_section`): its heading (bold 17) unless the header names it
 * already, a note, a card of rows with lines between, and a line under it. */
export function SettingsSection({ title, heading = true, value, note, below, first, children }: { title: string; heading?: boolean; value?: string | null; note?: string | null; below?: string | null; first?: boolean; children: ReactNode }) {
  const t = useTheme();
  return (
    <View>
      {heading ? (
        <View style={{ marginTop: 30, marginBottom: 10, height: 20, flexDirection: 'row', alignItems: 'center' }}>
          <Text numberOfLines={1} style={[t.font('bold', 17), { color: t.color.text, marginLeft: 2, flex: 1 }]}>
            {title}
          </Text>
          {value ? <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginRight: 2 }]}>{value}</Text> : null}
        </View>
      ) : (
        <View style={{ height: first ? 24 : 30 }} />
      )}
      {note ? <Text style={[t.font('regular', 13), { color: t.color.textDim, marginBottom: 12 }]}>{note}</Text> : null}
      <View style={{ backgroundColor: t.glassPanel(0.06), borderWidth: 1, borderColor: t.glassPanel(0.05), borderRadius: Math.min(32, Math.max(0, t.tokens.radius.panel)), paddingHorizontal: 20, paddingVertical: 6 }}>
        {children}
      </View>
      {below ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 6 }]}>{below}</Text> : null}
    </View>
  );
}

/** A row (`setting_row`): its title and what it does on the left, its control on the
 * right; on a phone a control too wide to sit beside the text goes under it. */
export function SettingRow({ title, desc, enabled = true, children }: { title: string; desc?: string | null; enabled?: boolean; children?: ReactNode }) {
  const t = useTheme();
  return (
    <View style={{ minHeight: 58, paddingVertical: 13, flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', columnGap: 20, rowGap: 10 }}>
      <View style={{ flexGrow: 1, flexShrink: 1, flexBasis: 180, minWidth: 190, opacity: enabled ? 1 : 0.45 }}>
        <Text style={[t.font('semibold', 14.5), { color: t.color.text }]}>{title}</Text>
        {desc ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 3 }]}>{desc}</Text> : null}
      </View>
      {children}
    </View>
  );
}

function Divider() {
  const t = useTheme();
  return <View style={{ height: 1, backgroundColor: t.glassPanel(0.07) }} />;
}

/** A row's control, as the core gives it; a change goes back to it. */
function Control({ row, hold }: { row: Row; hold(held: boolean): void }) {
  const t = useTheme();
  const c = row.control;
  const set = (v: unknown) => setSetting(row.key, v);
  switch (c.kind) {
    case 'toggle':
      return <Toggle on={c.on} enabled={row.enabled} label={row.title} onChange={set} />;
    case 'choice':
      return <Dropdown value={c.value} label={c.label} options={c.options} width={c.width} name={row.title} enabled={row.enabled} onPick={set} />;
    case 'slider':
      return <StepSlider spec={c} name={row.title} enabled={row.enabled} hold={hold} onChange={set} />;
    case 'pills':
      return (
        <View style={{ flexDirection: 'row', columnGap: 6 }}>
          {c.pills.map((p) => (
            <Pill key={p.act} label={p.label} glyph={glyphOf(p.glyph) ?? undefined} primary={p.primary} disabled={!row.enabled} onPress={() => set(p.act)} />
          ))}
        </View>
      );
    case 'busy':
      return <ActivityIndicator color={t.color.text} />;
    default:
      return null;
  }
}

/** The custom proxy's address (`text_field`), its Save and the note beside it. */
function Field({ row }: { row: Row & { control: { kind: 'field' } } }) {
  const t = useTheme();
  const c = row.control;
  const [focus, setFocus] = useState(false);
  return (
    <View style={{ paddingTop: 12, paddingBottom: 12 }}>
      <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginBottom: 8 }]}>{c.label}</Text>
      <TextInput
        defaultValue={c.value}
        onChangeText={(v) => setSetting(row.key, v)}
        onSubmitEditing={() => setSetting('proxy_url_save', true)}
        onFocus={() => setFocus(true)}
        onBlur={() => setFocus(false)}
        autoCapitalize="none"
        autoCorrect={false}
        placeholder={c.hint}
        placeholderTextColor={t.color.textFaint}
        selectionColor={t.color.accent}
        style={[
          t.font('regular', 14),
          { height: 42, borderRadius: t.corner(10), paddingHorizontal: 14, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(focus ? 0.11 : 0.08), borderWidth: 1, borderColor: t.glass(focus ? 0.24 : 0.06) },
        ]}
      />
      <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 10, columnGap: 8 }}>
        <Pill label={c.save.label} primary={c.save.primary} onPress={() => c.save.primary && setSetting('proxy_url_save', true)} />
        <Text style={[t.font('regular', 12.5), { color: t.color.textDim, flex: 1 }]}>{c.note}</Text>
      </View>
    </View>
  );
}

function Rows({ rows, hold }: { rows: Row[]; hold(held: boolean): void }) {
  const t = useTheme();
  return (
    <>
      {rows.map((r, i) => (
        <View key={`${r.key}-${i}`}>
          {i > 0 && r.control.kind !== 'error' ? <Divider /> : null}
          {r.control.kind === 'field' ? (
            <Field row={r as Row & { control: { kind: 'field' } }} />
          ) : r.control.kind === 'error' ? (
            <Text style={[t.font('regular', 12.5), { color: '#ff3048', marginBottom: 8 }]}>{r.title}</Text>
          ) : (
            <SettingRow title={r.title} desc={r.desc} enabled={r.enabled}>
              <Control row={r} hold={hold} />
            </SettingRow>
          )}
        </View>
      ))}
    </>
  );
}

function Sections({ sections, hold }: { sections: SettingSection[]; hold(held: boolean): void }) {
  return (
    <>
      {sections.map((s, i) => (
        <SettingsSection key={`${s.title}-${i}`} title={s.title} heading={s.heading} value={s.value} note={s.note} below={s.below} first={i === 0}>
          <Rows rows={s.rows} hold={hold} />
        </SettingsSection>
      ))}
    </>
  );
}

/** Settings' search box (`settings_search`): 34 tall on glass, the query's clear button. */
function SearchBox({ query, setQuery }: { query: string; setQuery(q: string): void }) {
  const t = useTheme();
  return (
    <View style={{ height: 34, borderRadius: t.corner(9), backgroundColor: t.glass(0.07), flexDirection: 'row', alignItems: 'center', marginTop: 12, marginBottom: 6 }}>
      <Icon glyph={I.SEARCH} size={14} color={t.color.textDim} style={{ marginLeft: 16 - 7, width: 14 }} />
      <TextInput
        value={query}
        onChangeText={setQuery}
        placeholder={tr('settings-search-box')}
        placeholderTextColor={t.color.textFaint}
        selectionColor={t.color.accent}
        style={[t.font('regular', 13.5), { flex: 1, color: t.color.text, marginLeft: 8, paddingVertical: 0 }]}
      />
      {query ? (
        <Pressable accessibilityLabel={tr('settings-clear')} onPress={() => setQuery('')} hitSlop={6} style={({ pressed }) => ({ width: 24, height: 24, borderRadius: 12, marginRight: 5, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
          <Icon glyph={I.X} size={13} color={t.color.textDim} />
        </Pressable>
      ) : null}
    </View>
  );
}

/** A category's row (`settings_nav_row`, with its chevron): 44 tall, its icon and name. */
function TabRow({ tab }: { tab: SettingsTabRow }) {
  const t = useTheme();
  const icon = 'glyph' in tab.icon ? glyphOf(tab.icon.glyph) : null;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tab.label}
      onPress={() => openSettings(tab.id)}
      style={({ pressed }) => ({ height: 44, marginBottom: 2, borderRadius: t.corner(8), backgroundColor: pressed ? t.glass(0.05) : 'transparent', justifyContent: 'center' })}
    >
      <View style={{ position: 'absolute', left: 20 - 8, width: 16, height: 16, alignItems: 'center', justifyContent: 'center' }}>
        {icon ? <Icon glyph={icon} size={16} color={t.color.textDim} /> : 'path' in tab.icon ? <PathIcon d={tab.icon.path} size={16} color={t.color.textDim} /> : null}
      </View>
      <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: t.color.text, marginLeft: 40, marginRight: 32 }]}>
        {tab.label}
      </Text>
      <Icon glyph={I.CHEVRON_RIGHT} size={15} color={t.color.textFaint} style={{ position: 'absolute', right: 16 - 7.5, width: 15 }} />
    </Pressable>
  );
}

/** What needs a restart to apply (`restart_reasons`), and the pill that does it. */
function Restart({ reasons }: { reasons: string[] }) {
  const t = useTheme();
  if (!reasons.length) return null;
  return (
    <View style={{ marginTop: 16, flexDirection: 'row', alignItems: 'center', columnGap: 12 }}>
      <Text style={[t.font('regular', 12.5), { color: t.color.textDim, flex: 1 }]}>{reasons.join('\n\n')}</Text>
      <Pill label={tr('settings-restart-to-apply')} primary onPress={() => setSetting('restart', true)} />
    </View>
  );
}

export function Settings() {
  const t = useTheme();
  const frame = useShell();
  const [query, setQuery] = useState('');
  // A category opened starts without a search (`settings_open`).
  const [was, setWas] = useState(frame.settingsTab);
  if (was !== frame.settingsTab) {
    setWas(frame.settingsTab);
    setQuery('');
  }
  const searching = !!query.trim();
  const view = useSettings(searching ? null : frame.settingsTab, query);
  // The page doesn't scroll while a slider is held.
  const [held, setHeld] = useState(false);
  return (
    <ScrollView scrollEnabled={!held} keyboardShouldPersistTaps="handled" contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}>
      <Restart reasons={view.restart} />
      {view.kind !== 'page' ? <SearchBox query={query} setQuery={setQuery} /> : null}
      {view.kind === 'list'
        ? view.groups.map((g, i) => (
            <View key={g.title}>
              <View style={{ height: i === 0 ? 24 : 34, justifyContent: 'flex-end', paddingBottom: 7 }}>
                <Text style={[t.font('semibold', 12), { color: t.color.textFaint, marginLeft: 10 }]}>{g.title}</Text>
              </View>
              {g.tabs.map((tab) => (
                <TabRow key={tab.id} tab={tab} />
              ))}
            </View>
          ))
        : null}
      {view.kind === 'page' || (view.kind === 'search' && view.sections.length) ? <Sections sections={view.sections} hold={setHeld} /> : null}
      {view.kind === 'search' && !view.sections.length ? (
        <View style={{ alignItems: 'center', marginTop: 96 }}>
          <Icon glyph={I.SEARCH} size={32} color={t.color.textFaint} />
          <Text style={[t.font('semibold', 16), { color: t.color.textDim, marginTop: 14, textAlign: 'center' }]}>{view.noMatch}</Text>
        </View>
      ) : null}
    </ScrollView>
  );
}
