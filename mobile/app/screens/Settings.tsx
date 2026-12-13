// Settings (`pages::settings_sheet`), as a narrow window shows it, which is a phone's
// layout: the search box and the categories under their groups; a category's page of
// sections; or, while searching, what's found in all of them under each category's name
// (docs/mobile/ui-spec.md §4). The core lays every row out (mobile/rust/src/settings.rs);
// this draws them.
import { useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { ActivityIndicator, Image, Linking, Pressable, ScrollView, Text, TextInput, View, useWindowDimensions } from 'react-native';
import { openSettings, setSetting, tr, useSettings, useShell, type SettingRow as Row, type SettingSection, type SettingsTabRow, type ThemeCard } from '../core';
import YtmCore from '../modules/ytm-core';
import { APP_ICONS } from '../ui/appIcons';
import { ColorSwatch } from '../ui/colorPick';
import { useTheme } from '../theme';
import { SpotifyBadge } from '../ui/SpotifyBadge';
import { Pill } from '../ui/controls';
import { CookieSheet } from '../ui/CookieSheet';
import { I, Icon, M, MIcon, glyphOf } from '../ui/icon';
import { Dropdown, EqBands, SourceRow, StepSlider, Toggle, type Opened } from '../ui/settingControls';
import { openPlayOn } from '../ui/PlayOn';
import { GUTTER } from '../ui/Shelf';

/** A section (`settings_section`): its heading (bold 17) unless the header names it
 * already, a note, a card of rows with lines between, and a line under it. */
export function SettingsSection({ title, heading = true, value, note, below, first, bare, children }: { title: string; heading?: boolean; value?: string | null; note?: string | null; below?: string | null; first?: boolean; bare?: boolean; children: ReactNode }) {
  const t = useTheme();
  // A theme may lay the rows on the page itself, a line across between them.
  const flat = !!t.tokens.preset.app?.settings_flat;
  const edge = flat ? FLAT_EDGE - GUTTER : 2;
  return (
    <View>
      {heading ? (
        <View style={{ marginTop: 30, marginBottom: 10, height: 20, flexDirection: 'row', alignItems: 'center' }}>
          <Text numberOfLines={1} style={[t.font('bold', 17), { color: t.color.text, marginLeft: edge, flex: 1 }]}>
            {title}
          </Text>
          {value ? <Text style={[t.font('semibold', 13), { color: t.color.textDim, marginRight: edge }]}>{value}</Text> : null}
        </View>
      ) : (
        <View style={{ height: flat ? (first ? 0 : 16) : first ? 24 : 30 }} />
      )}
      {note ? <Text style={[t.font('regular', 13), { color: t.color.textDim, marginBottom: 12, marginHorizontal: flat ? edge : 0 }]}>{note}</Text> : null}
      {bare ? (
        <View style={{ paddingTop: 6 }}>{children}</View>
      ) : flat ? (
        <View style={{ marginHorizontal: -GUTTER, paddingHorizontal: FLAT_EDGE }}>
          {children}
          <Divider />
        </View>
      ) : (
        <View style={{ backgroundColor: t.glassPanel(0.06), borderWidth: 1, borderColor: t.glassPanel(0.05), borderRadius: Math.min(32, Math.max(0, t.tokens.radius.panel)), paddingHorizontal: 20, paddingVertical: 6 }}>
          {children}
        </View>
      )}
      {below ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: flat ? 10 : 6, marginHorizontal: flat ? edge : 0 }]}>{below}</Text> : null}
    </View>
  );
}

/** A row (`setting_row`): its title and what it does on the left, its control on the
 * right; on a phone a control too wide to sit beside the text goes under it. */
export function SettingRow({ title, desc, enabled = true, lead, onPress, children }: { title: string; desc?: string | null; enabled?: boolean; lead?: ReactNode; onPress?: (() => void) | null; children?: ReactNode }) {
  const t = useTheme();
  // On the page itself (`settings_flat`), the text is YouTube Music's: 16 over 14, 16 above and below.
  const flat = !!t.tokens.preset.app?.settings_flat;
  const line = (
    <View style={{ minHeight: 58, paddingVertical: flat ? 16 : 13, flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', columnGap: flat ? 16 : 20, rowGap: 10 }}>
      <View style={{ flexGrow: 1, flexShrink: 1, flexBasis: 180, minWidth: 190, opacity: enabled ? 1 : 0.45, flexDirection: 'row', alignItems: 'center', columnGap: 16 }}>
        {lead}
        <View style={{ flex: 1 }}>
          <Text style={[t.font(flat ? 'regular' : 'semibold', flat ? 16 : 14.5), flat ? { lineHeight: 22 } : null, { color: t.color.text }]}>{title}</Text>
          {desc ? <Text style={[t.font('regular', flat ? 14 : 12.5), flat ? { lineHeight: 19 } : null, { color: t.color.textDim, marginTop: flat ? 0 : 3 }]}>{desc}</Text> : null}
        </View>
      </View>
      {children}
    </View>
  );
  // A flat list's row is pressed whole, as a preference is: its switch flips, its choice opens.
  if (!flat || !onPress) return line;
  return (
    <Pressable accessible={false} disabled={!enabled} android_ripple={{ color: t.glass(0.1) }} onPress={onPress} style={{ marginHorizontal: -FLAT_EDGE, paddingHorizontal: FLAT_EDGE }}>
      {line}
    </Pressable>
  );
}

/** How far in a flat list's rows start: YouTube Music's 24. */
const FLAT_EDGE = 24;

export function Divider() {
  const t = useTheme();
  // On the page itself the line runs from edge to edge.
  if (t.tokens.preset.app?.settings_flat) return <View style={{ height: 1, marginHorizontal: -FLAT_EDGE, backgroundColor: t.glass(0.08) }} />;
  return <View style={{ height: 1, backgroundColor: t.glassPanel(0.07) }} />;
}

/** A row's control, as the core gives it; a change goes back to it. */
function Control({ row, hold, opened }: { row: Row; hold(held: boolean): void; opened?: Opened }) {
  const t = useTheme();
  const c = row.control;
  const set = (v: unknown) => setSetting(row.key, v);
  // A colour beside it (Custom accent, the flat background's), 8 points after.
  const swatch = (c.kind === 'toggle' || c.kind === 'choice') && c.swatch ? <ColorSwatch color={c.swatch.color} name={c.swatch.name} onChange={(hex) => setSetting(c.swatch!.key, hex)} /> : null;
  switch (c.kind) {
    case 'toggle':
      return (
        <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 8 }}>
          <Toggle on={c.on} enabled={row.enabled} label={row.title} onChange={set} />
          {swatch}
        </View>
      );
    case 'choice':
      return (
        <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 8 }}>
          <Dropdown value={c.value} label={c.label} options={c.options} width={c.width} name={row.title} enabled={row.enabled} opened={opened} onPick={set} />
          {swatch}
        </View>
      );
    case 'stepper':
      return <Stepper label={c.label} more={c.more} less={c.less} moreTip={c.moreTip} lessTip={c.lessTip} onStep={(up) => set(up ? 'more' : 'less')} />;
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
    case 'playOn':
      return <PlayOnButton label={c.label} name={row.title} />;
    case 'cookies':
      // Its pill opens the sheet to paste them in; what's pasted is this row's value.
      return (
        <>
          <Pill label={c.label} disabled={!row.enabled} onPress={() => opened?.[1](true)} />
          <CookieSheet spec={c} open={!!opened?.[0]} onClose={() => opened?.[1](false)} onSubmit={set} />
        </>
      );
    default:
      return null;
  }
}

/** A row and its control. Pressed anywhere, a switch flips and a choice opens (where rows
 * take presses: a flat list). */
function Line({ row, hold }: { row: Row; hold(held: boolean): void }) {
  const opened = useState(false);
  const c = row.control;
  const press = c.kind === 'toggle' ? () => setSetting(row.key, !c.on) : c.kind === 'choice' || c.kind === 'cookies' ? () => opened[1](true) : null;
  return (
    <SettingRow title={row.title} desc={row.desc} enabled={row.enabled} lead={row.badge === 'spotify' ? <SpotifyBadge size={44} /> : null} onPress={press}>
      <Control row={row} hold={hold} opened={opened} />
    </SettingRow>
  );
}

/** "Play on"'s button (`play_on_picker`): a dropdown named for where it plays, opening
 * the menu (ui/PlayOn.tsx) under it. */
function PlayOnButton({ label, name }: { label: string; name: string }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const screen = useWindowDimensions();
  const open = () => ref.current?.measureInWindow((x, y, w, h) => openPlayOn(x, y, w, h));
  return (
    <Pressable ref={ref} accessibilityRole="button" accessibilityLabel={name} accessibilityValue={{ text: label }} onPress={open}>
      {({ pressed }) => (
        <View style={{ width: Math.min(210, screen.width - 72), height: 36, borderRadius: t.corner(10), backgroundColor: t.glass(0.08 + 0.05 * (pressed ? 1 : 0)), justifyContent: 'center' }}>
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text, marginLeft: 14, marginRight: 30 }]}>
            {label}
          </Text>
          <Icon glyph={I.CHEVRON_DOWN} size={15} color={t.color.textDim} style={{ position: 'absolute', right: 18 - 7.5, width: 15 }} />
        </View>
      )}
    </Pressable>
  );
}

/** A stepper (`percent_stepper`): −, the value, + (each 28×26), a press for a hint. */
function Stepper({ label, more, less, moreTip, lessTip, onStep }: { label: string; more: boolean; less: boolean; moreTip: string; lessTip: string; onStep(up: boolean): void }) {
  const t = useTheme();
  const button = (up: boolean, on: boolean, tip: string) => (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tip}
      disabled={!on}
      onPress={() => onStep(up)}
      hitSlop={6}
      style={({ pressed }) => ({ minWidth: 28, height: 26, borderRadius: t.corner(6), alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(pressed ? 0.16 : 0.08), opacity: on ? 1 : 0.4 })}
    >
      <Text style={[t.font('regular', 15), { color: t.color.text }]}>{up ? '+' : '−'}</Text>
    </Pressable>
  );
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 8 }}>
      {button(false, less, lessTip)}
      <Text style={[t.font('semibold', 13), { color: t.color.text, minWidth: 40, textAlign: 'center' }]}>{label}</Text>
      {button(true, more, moreTip)}
    </View>
  );
}

/** A theme's built-in look, with no cover of its own (`theme_card`'s drawing): circles in
 * the accent and violet, a square, and three bars, on a dark violet. */
function BuiltInCover({ w, h }: { w: number; h: number }) {
  const t = useTheme();
  const c = { x: w / 2, y: h / 2 };
  const circle = (x: number, y: number, r: number, color: string) => <View style={{ position: 'absolute', left: x - r, top: y - r, width: 2 * r, height: 2 * r, borderRadius: r, backgroundColor: color }} />;
  const sq = 0.42 * h;
  return (
    <View style={{ width: w, height: h, backgroundColor: 'rgb(22,18,28)', overflow: 'hidden' }}>
      {circle(c.x - 0.18 * w, c.y, 0.42 * h, t.color.accent + '59')}
      {circle(c.x + 0.2 * w, c.y + 0.1 * h, 0.36 * h, 'rgba(110,80,200,0.3)')}
      <View style={{ position: 'absolute', left: c.x - 0.22 * w - sq / 2, top: c.y - sq / 2, width: sq, height: sq, borderRadius: 6, backgroundColor: t.glassPanel(0.25) }} />
      {[0.34, 0.42, 0.28].map((len, i) => (
        <View key={i} style={{ position: 'absolute', left: c.x - 0.02 * w, top: c.y - 0.12 * h + i * 0.13 * h - 0.035 * h, width: len * w, height: 0.07 * h, borderRadius: 4, backgroundColor: `rgba(255,255,255,${i === 1 ? 0.9 : 0.35})` }} />
      ))}
    </View>
  );
}

const covers = new Map<string, string | null>();

/** The theme gallery (`themes`, `theme_card`): two cards across on a phone, each its cover
 * (16:10), name and who made it; the theme picked ringed in white with a tick. */
function ThemeGrid({ cards, onPick }: { cards: ThemeCard[]; onPick(id: string): void }) {
  const t = useTheme();
  const [avail, setAvail] = useState(0);
  const gap = 16;
  const cols = 2;
  const w = Math.floor((avail + gap) / cols - gap);
  const imgH = Math.round(w * 0.625);
  return (
    <View onLayout={(e) => setAvail(e.nativeEvent.layout.width)} style={{ flexDirection: 'row', flexWrap: 'wrap', columnGap: gap, rowGap: gap + 4 }}>
      {avail
        ? cards.map((p) => {
            if (p.cover && !covers.has(p.id)) covers.set(p.id, YtmCore.themeCover(p.id));
            const uri = p.cover ? covers.get(p.id) : null;
            return (
              <Pressable key={p.id} accessibilityRole="button" accessibilityLabel={p.name} accessibilityState={{ selected: p.selected }} onPress={() => onPick(p.id)} style={{ width: w }}>
                {({ pressed }) => (
                  <>
                    <View style={{ position: 'absolute', left: -6, right: -6, top: -6, bottom: -6, borderRadius: t.corner(16), backgroundColor: t.glass(0.04 * (pressed ? 1 : 0) + 0.06 * (p.selected ? 1 : 0)) }} />
                    <View style={{ width: w, height: imgH }}>
                      {p.selected ? <View style={{ position: 'absolute', left: -4.5, top: -4.5, right: -4.5, bottom: -4.5, borderRadius: t.corner(12) + 2.5, borderWidth: 2.5, borderColor: '#ffffff' }} /> : null}
                      <View style={{ width: w, height: imgH, borderRadius: t.corner(10), overflow: 'hidden' }}>
                        {uri ? <Image source={{ uri }} style={{ width: w, height: imgH }} /> : <BuiltInCover w={w} h={imgH} />}
                      </View>
                      {p.selected ? (
                        <View style={{ position: 'absolute', right: 18 - 12, top: 18 - 12, width: 24, height: 24, borderRadius: 12, backgroundColor: '#ffffff', alignItems: 'center', justifyContent: 'center' }}>
                          <Icon glyph={I.CHECK} size={14} color="rgb(15,15,15)" />
                        </View>
                      ) : null}
                    </View>
                    <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text, marginTop: 10 - 3, marginLeft: 2 }]}>
                      {p.name}
                    </Text>
                    <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textFaint, marginLeft: 2, marginTop: 1 }]}>
                      {p.byline}
                    </Text>
                  </>
                )}
              </Pressable>
            );
          })
        : null}
    </View>
  );
}

/** Settings › App icon's tiles (`app_icons`): five across where they fit, else two, each
 * the icon over its name; the one in use in the accent. */
function AppIconGrid({ tiles, onPick }: { tiles: { id: string; name: string; selected: boolean }[]; onPick(id: string): void }) {
  const t = useTheme();
  const [avail, setAvail] = useState(0);
  const gap = 12;
  const cols = avail + gap >= 5 * (92 + gap) ? 5 : 2;
  const w = Math.floor((avail + gap) / cols - gap);
  return (
    <View onLayout={(e) => setAvail(e.nativeEvent.layout.width)} style={{ flexDirection: 'row', flexWrap: 'wrap', gap }}>
      {avail
        ? tiles.map((tile) => (
            <Pressable
              key={tile.id}
              accessibilityRole="button"
              accessibilityLabel={tile.name}
              accessibilityState={{ selected: tile.selected }}
              onPress={() => !tile.selected && onPick(tile.id)}
              style={({ pressed }) => ({
                width: w,
                height: 112,
                borderRadius: t.corner(12),
                borderWidth: 2,
                borderColor: tile.selected ? t.color.accent : t.glass(0.06),
                backgroundColor: tile.selected ? t.color.accent + '24' : t.glass(0.03 + 0.04 * (pressed ? 1 : 0)),
                alignItems: 'center',
              })}
            >
              <Image source={APP_ICONS[tile.id]} style={{ width: 56, height: 56, marginTop: 46 - 28 - 2 }} />
              <Text numberOfLines={1} style={[t.font('semibold', w < 108 ? 12 : 13), { color: t.color.text, position: 'absolute', top: 84 - 10, left: 6, right: 6, textAlign: 'center' }]}>
                {tile.name}
              </Text>
            </Pressable>
          ))
        : null}
    </View>
  );
}

/** The last thing on About (`settings_sign_off`): the app's icon, its name and how many
 * times it's been downloaded, centred. */
function SignOff({ name, text, icon }: { name: string; text: string; icon: string }) {
  const t = useTheme();
  return (
    <View style={{ marginTop: 40, height: 96, alignItems: 'center' }}>
      <Image source={APP_ICONS[icon] ?? APP_ICONS.sumi} style={{ width: 44, height: 44 }} />
      <Text style={[t.font('bold', 17), { color: t.color.text, marginTop: 4 }]}>{name}</Text>
      <Text style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 4 }]}>{text}</Text>
    </View>
  );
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
        onSubmitEditing={() => c.submit && setSetting(c.submit, true)}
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
      {c.link ? (
        <Text onPress={() => Linking.openURL(c.link!.url)} style={[t.font('regular', 12.5), { color: t.light ? 'rgb(0,102,204)' : 'rgb(62,166,255)', marginTop: 8 }]}>
          {c.link.label}
        </Text>
      ) : null}
      {c.save ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 10, columnGap: 8 }}>
          <Pill label={c.save.label} primary={c.save.primary} onPress={() => c.save!.primary && setSetting(c.save!.key, true)} />
          {c.note ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, flex: 1 }]}>{c.note}</Text> : null}
        </View>
      ) : null}
    </View>
  );
}

function Rows({ rows, hold }: { rows: Row[]; hold(held: boolean): void }) {
  const t = useTheme();
  return (
    <>
      {rows.map((r, i) => (
        <View key={`${r.key}-${i}`}>
          {i > 0 && r.control.kind !== 'error' && !(r.control.kind === 'source' && rows[i - 1].control.kind === 'source') ? <Divider /> : null}
          {r.control.kind === 'eq' ? (
            <View style={{ paddingVertical: 10 }}>
              <EqBands spec={r.control} enabled={r.enabled} zero={tr('settings-0-db')} hold={hold} onChange={(band, db) => setSetting(r.key, [band, db])} />
            </View>
          ) : r.control.kind === 'source' ? (
            <SourceRow name={r.title} on={r.control.on} sync={r.control.sync} up={r.control.up} down={r.control.down} upTip={r.control.upTip} downTip={r.control.downTip} onChange={(a) => setSetting(r.key, a)} />
          ) : r.control.kind === 'field' ? (
            <Field row={r as Row & { control: { kind: 'field' } }} />
          ) : r.control.kind === 'error' ? (
            <Text style={[t.font('regular', 12.5), { color: '#ff3048', marginBottom: 8 }]}>{r.title}</Text>
          ) : (
            <Line row={r} hold={hold} />
          )}
        </View>
      ))}
    </>
  );
}

function Sections({ sections, hold }: { sections: SettingSection[]; hold(held: boolean): void }) {
  return (
    <>
      {sections.map((s, i) => {
        // The theme gallery isn't a card of rows: its cards stand on the page.
        const grid = s.rows.length === 1 && s.rows[0].control.kind === 'themes' ? s.rows[0] : null;
        const only = s.rows.length === 1 ? s.rows[0] : null;
        if (only?.control.kind === 'signoff') return <SignOff key="sign-off" name={only.title} text={only.desc ?? ''} icon={only.control.icon} />;
        if (only?.control.kind === 'appicons') {
          const tiles = only.control.tiles;
          return (
            <SettingsSection key={`${s.title}-${i}`} title={s.title} heading={s.heading} value={s.value} note={s.note} first={i === 0} bare>
              <AppIconGrid tiles={tiles} onPick={(id) => setSetting(only.key, id)} />
            </SettingsSection>
          );
        }
        return (
          <SettingsSection key={`${s.title}-${i}`} title={s.title} heading={s.heading} value={s.value} note={s.note} below={s.below} first={i === 0} bare={!!grid}>
            {grid && grid.control.kind === 'themes' ? <ThemeGrid cards={grid.control.cards} onPick={(id) => setSetting(grid.key, id)} /> : <Rows rows={s.rows} hold={hold} />}
          </SettingsSection>
        );
      })}
    </>
  );
}

/** Settings' search box (`settings_search`): the search page's pill, the query's clear
 * button at its end. */
function SearchBox({ query, setQuery }: { query: string; setQuery(q: string): void }) {
  const t = useTheme();
  return (
    <View style={{ height: 48, borderRadius: 24, backgroundColor: t.glass(0.1), flexDirection: 'row', alignItems: 'center', marginTop: 8, marginBottom: 8 }}>
      <View style={{ width: 48, alignItems: 'center' }}>
        <MIcon glyph={M.SEARCH} size={24} />
      </View>
      <TextInput
        value={query}
        onChangeText={setQuery}
        placeholder={tr('settings-search-box')}
        placeholderTextColor={t.color.textDim}
        selectionColor={t.color.accent}
        style={[t.font('regular', 16), { flex: 1, color: t.color.text, paddingVertical: 0, paddingLeft: 0, lineHeight: undefined }]}
      />
      {query ? (
        <Pressable accessibilityLabel={tr('settings-clear')} onPress={() => setQuery('')} style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.CLOSE} size={24} />
        </Pressable>
      ) : (
        <View style={{ width: 16 }} />
      )}
    </View>
  );
}

/** A category's row (`settings_nav_row`), as YouTube Music lists its own: its name alone,
 * 24 points in, the rows 54 apart. */
function TabRow({ tab }: { tab: SettingsTabRow }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={tab.label} onPress={() => openSettings(tab.id)} android_ripple={{ color: t.glass(0.1) }} style={{ marginHorizontal: -GUTTER, paddingHorizontal: 24, paddingVertical: 16 }}>
      <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text }]}>
        {tab.label}
      </Text>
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
              {/* A line between the groups: YouTube Music's list has no headings. */}
              {i ? <View style={{ height: 1, marginHorizontal: -GUTTER, marginVertical: 8, backgroundColor: t.glass(0.12) }} /> : null}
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
