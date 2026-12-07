// Settings (`pages::settings`), as a narrow window shows it: one category at a time.
// For now its Account (`settings_account`), where the account button leads: signing in
// and out. The categories and the rest of their settings come with milestone 9.
import type { ReactNode } from 'react';
import { ActivityIndicator, ScrollView, Text, View } from 'react-native';
import { act, tr, useAccount } from '../core';
import { useTheme } from '../theme';
import { Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { GUTTER } from '../ui/Shelf';

/** A section: its heading (bold 17), then a card of rows (`settings_section`, `settings_card`). */
export function SettingsSection({ title, children }: { title: string; children: ReactNode }) {
  const t = useTheme();
  return (
    <View>
      <Text style={[t.font('bold', 17), { color: t.color.text, marginTop: 30, marginBottom: 10, marginLeft: 2 }]}>{title}</Text>
      <View style={{ backgroundColor: t.glassPanel(0.06), borderWidth: 1, borderColor: t.glassPanel(0.05), borderRadius: t.tokens.radius.panel, paddingHorizontal: 20, paddingVertical: 6 }}>{children}</View>
    </View>
  );
}

/** A row: its title and what it does on the left, its control on the right (`setting_row`).
 * On a phone a control too wide to sit beside the text goes under it. */
export function SettingRow({ title, desc, children }: { title: string; desc?: string; children?: ReactNode }) {
  const t = useTheme();
  return (
    <View style={{ minHeight: 58, paddingVertical: 13, flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', columnGap: 20, rowGap: 10 }}>
      <View style={{ flexGrow: 1, flexShrink: 1, flexBasis: 180 }}>
        <Text style={[t.font('semibold', 14.5), { color: t.color.text }]}>{title}</Text>
        {desc ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 3 }]}>{desc}</Text> : null}
      </View>
      {children}
    </View>
  );
}

function Account() {
  const t = useTheme();
  const a = useAccount();
  return (
    <>
      <SettingsSection title={tr('settings-account')}>
        {a.signedIn ? (
          <SettingRow title={a.name ?? 'YouTube Music'} desc={tr('settings-signed-in-desc-android')}>
            <Pill label={tr('settings-sign-out')} glyph={I.LOG_OUT} onPress={() => act({ type: 'SignOut' })} />
          </SettingRow>
        ) : (
          <SettingRow title={tr('settings-not-signed-in')} desc={tr('settings-not-signed-in-desc')}>
            {a.signingIn ? (
              <ActivityIndicator color={t.color.text} />
            ) : (
              <Pill label={tr('settings-sign-in-with-google')} glyph={I.CIRCLE_USER} primary onPress={() => act({ type: 'SignIn' })} />
            )}
          </SettingRow>
        )}
      </SettingsSection>
      {a.signingIn ? <Text style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 6 }]}>{tr('settings-sign-in-finish')}</Text> : null}
    </>
  );
}

export function Settings() {
  return (
    <ScrollView contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}>
      <Account />
    </ScrollView>
  );
}
