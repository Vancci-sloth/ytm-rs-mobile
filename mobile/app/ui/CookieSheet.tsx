// Sign in with cookies (`account::cookie_paste_box`): a sheet up from the foot with how to
// get them, a box to paste them in and Sign in. A phone's browser has no developer tools,
// so the words say to copy them on a computer and send them here; the desktop's "Open in
// browser" isn't offered. What's pasted is checked by the core, as the desktop's is: a
// YouTube Music Cookie header without SAPISID, or a Spotify sp_dc that's no good, says so.
import { useState } from 'react';
import { Modal, ScrollView, Text, TextInput, View } from 'react-native';
import { useTheme } from '../theme';
import { Pill } from './controls';
import { BottomSheet } from './Sheet';

export type CookieSpec = { title: string; instructions: string; hint: string; submit: string };

export function CookieSheet({ spec, open, onClose, onSubmit }: { spec: CookieSpec; open: boolean; onClose(): void; onSubmit(text: string): void }) {
  return (
    <Modal transparent visible={open} animationType="none" onRequestClose={onClose} statusBarTranslucent navigationBarTranslucent>
      {open ? <Body spec={spec} onClose={onClose} onSubmit={onSubmit} /> : null}
    </Modal>
  );
}

function Body({ spec, onClose, onSubmit }: { spec: CookieSpec; onClose(): void; onSubmit(text: string): void }) {
  const t = useTheme();
  const [text, setText] = useState('');
  const [focus, setFocus] = useState(false);
  const ok = text.trim().length > 0;
  return (
    <BottomSheet title={spec.title} onClose={onClose}>
      {(leave) => {
        const submit = () => ok && leave(() => onSubmit(text));
        return (
          <ScrollView style={{ flexShrink: 1 }} keyboardShouldPersistTaps="handled" contentContainerStyle={{ paddingHorizontal: 16, paddingBottom: 16 }}>
            <Text style={[t.font('regular', 14), { color: t.color.textDim, lineHeight: 20 }]}>{spec.instructions}</Text>
            <View style={{ height: 16 }} />
            <TextInput
              accessibilityLabel={spec.hint}
              autoFocus
              value={text}
              onChangeText={setText}
              onFocus={() => setFocus(true)}
              onBlur={() => setFocus(false)}
              onSubmitEditing={submit}
              returnKeyType="done"
              secureTextEntry
              autoCapitalize="none"
              autoCorrect={false}
              placeholder={spec.hint}
              placeholderTextColor={t.color.textFaint}
              selectionColor={t.color.accent}
              style={[
                t.font('regular', 15),
                { height: 48, borderRadius: t.corner(10), paddingHorizontal: 14, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(focus ? 0.11 : 0.08), borderWidth: 1, borderColor: t.glass(focus ? 0.24 : 0.06) },
              ]}
            />
            <View style={{ height: 16 }} />
            <View style={{ flexDirection: 'row', justifyContent: 'flex-end' }}>
              <Pill label={spec.submit} primary disabled={!ok} onPress={submit} />
            </View>
          </ScrollView>
        );
      }}
    </BottomSheet>
  );
}
